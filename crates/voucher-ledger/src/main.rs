//! The Ledger server. Runs on a home server, reachable only over Tailscale.
//!
//! Three threads share one Ledger behind a lock: one answers HTTP requests
//! from Enforcers and the CLI, one answers those held until something changes
//! (see `held`), and one checks Todoist and ClickUp every few minutes, or every
//! few seconds while someone is looking. The state is saved to disk after
//! every change.
//!
//! Configuration comes from environment variables (see `Config::from_env`).
//! API tokens are read from files that only their owner can read; they are
//! never logged.

mod held;

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::SigningKey;
use jiff::{Timestamp, civil::time, tz::TimeZone};
use serde::Serialize;
use tiny_http::{Header, Method, Request, Response, Server};
use voucher_ledger::{
    Change, DEFAULT_DAILY_GOAL, DaySummary, GoalRefusal, HISTORY_DAYS_MAX, Ledger, NewGoal,
    Scheduled, Settings, SourceKind,
    access::Access,
    apps::{AppReport, AppTime},
    clickup, default_blocklists, default_sources,
    faults::{Fault, Faults},
    todoist,
};

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| agent(Duration::from_secs(60)));

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into()
}

struct Config {
    /// Required on every request but `GET /key`, when set.
    access_code: Option<String>,
    /// A second, narrower code: reads, goals, and the Daily goal only
    /// (`voucher_ledger::access::Access::Coach`). None unless one is set.
    coach_code: Option<String>,
    data_dir: PathBuf,
    listen: String,
    poll_minutes: u64,
    todoist_token_file: PathBuf,
    todoist_excluded_projects: Vec<String>,
    clickup_token_file: PathBuf,
    clickup_team_id: Option<String>,
    clickup_user_id: Option<u64>,
    /// `POST /test/complete` and `/test/credit`, for test Ledgers only.
    test_tasks: bool,
}

impl Config {
    fn from_env() -> Config {
        let var = |name: &str| env::var(name).ok().filter(|v| !v.is_empty());
        let data_dir: PathBuf = var("VOUCHER_DATA_DIR").unwrap_or("data".into()).into();
        // Tokens live in the data folder unless set elsewhere, so the app's
        // Reconnect can save one without any server configuration.
        let token_file = |name: &str, default: &str| {
            var(name).map_or_else(|| data_dir.join(default), PathBuf::from)
        };
        Config {
            access_code: None,
            coach_code: None,
            todoist_token_file: token_file("VOUCHER_TODOIST_TOKEN_FILE", "todoist.token"),
            clickup_token_file: token_file("VOUCHER_CLICKUP_TOKEN_FILE", "clickup.token"),
            data_dir,
            listen: var("VOUCHER_LISTEN").unwrap_or("127.0.0.1:8787".into()),
            poll_minutes: var("VOUCHER_POLL_MINUTES")
                .map_or(5, |m| m.parse().expect("VOUCHER_POLL_MINUTES")),
            todoist_excluded_projects: var("VOUCHER_TODOIST_EXCLUDED_PROJECTS")
                .map(|list| list.split(',').map(|p| p.trim().to_string()).collect())
                .unwrap_or_default(),
            clickup_team_id: var("VOUCHER_CLICKUP_TEAM_ID"),
            clickup_user_id: var("VOUCHER_CLICKUP_USER_ID")
                .map(|id| id.parse().expect("VOUCHER_CLICKUP_USER_ID")),
            test_tasks: var("VOUCHER_TEST_TASKS").as_deref() == Some("1"),
        }
    }
}

/// A new Ledger's time zone: VOUCHER_TIME_ZONE, else TZ (as containers set
/// it), else the machine's own, else UTC. Days and Curfew run on it.
fn first_run_time_zone() -> TimeZone {
    ["VOUCHER_TIME_ZONE", "TZ"]
        .iter()
        .filter_map(|name| env::var(name).ok())
        .find_map(|zone| TimeZone::get(zone.trim()).ok())
        .unwrap_or_else(|| TimeZone::try_system().unwrap_or(TimeZone::UTC))
}

/// The starting settings for a brand-new Ledger. After the first run they
/// live in the saved state and change only through `POST /change`.
fn first_run_settings() -> Settings {
    Settings {
        time_zone: first_run_time_zone(),
        bank_limit: 12,
        unlock_minutes: 10,
        curfew_start: time(22, 0, 0, 0),
        curfew_end: time(6, 0, 0, 0),
        morning_boundary: time(6, 0, 0, 0),
        daily_goal: DEFAULT_DAILY_GOAL,
        earn_in_curfew: true,
        sources: default_sources(),
        blocklists: default_blocklists(),
        released_devices: Default::default(),
    }
}

fn main() {
    // A panic anywhere ends the Ledger, so its service restarts it: a request
    // thread that died holding the lock would otherwise leave every later
    // request failing on a poisoned lock while the process stays up.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        report(info);
        std::process::abort();
    }));
    let mut config = Config::from_env();
    // The port first: a second Ledger started on the same data by mistake
    // stops here, before it can write old state over the running one's.
    let server = Server::http(&config.listen).expect("bind the listen address");
    fs::create_dir_all(&config.data_dir).expect("create the data directory");
    config.access_code = load_or_create_access_code(&config.data_dir);
    config.coach_code = load_coach_code(&config.data_dir, config.access_code.as_deref());
    let key = load_or_create_key(&config.data_dir);
    let state_path = config.data_dir.join("state.json");
    let ledger = match read_if_there(&state_path) {
        Some(saved) => {
            Ledger::load(&text(saved, &state_path), key).expect("state.json is readable")
        }
        None => Ledger::new(first_run_settings(), key, Timestamp::now()),
    };
    let ledger = Arc::new(Mutex::new(ledger));
    save(&ledger.lock().unwrap(), &state_path);

    let config = Arc::new(config);
    poll_services(&config, &ledger, &state_path);
    let lists_path = config.data_dir.join("lists.json");
    if let Ok(saved) = fs::read_to_string(&lists_path)
        && let Ok(lists) = serde_json::from_str(&saved)
    {
        *LISTS.lock().unwrap() = lists;
    }
    ledger
        .lock()
        .unwrap()
        .set_lists(LISTS.lock().unwrap().clone());
    let lists_ledger = Arc::clone(&ledger);
    thread::spawn(move || refresh_lists_forever(&lists_path, &lists_ledger));
    let (held_ledger, held_state_path) = (Arc::clone(&ledger), state_path.clone());
    thread::spawn(move || answer_held_forever(&held_ledger, &held_state_path));

    eprintln!("voucher-ledger listening on {}", config.listen);
    // Each request on its own thread, so one slow device waits alone.
    let state_path = Arc::new(state_path);
    for request in server.incoming_requests() {
        let (ledger, state_path, config) = (
            Arc::clone(&ledger),
            Arc::clone(&state_path),
            Arc::clone(&config),
        );
        thread::spawn(move || handle(request, &ledger, &state_path, &config));
    }
}

/// Domains of each maintained list (`list:invidious`), refreshed daily.
static LISTS: Mutex<BTreeMap<String, Vec<String>>> = Mutex::new(BTreeMap::new());

/// Keeps the maintained lists fresh, and kept in `path` (loaded at start):
/// a Ledger that starts without internet blocks the last lists it had, not
/// none, and tries again in ten minutes instead of a day.
fn refresh_lists_forever(path: &Path, ledger: &Mutex<Ledger>) {
    loop {
        let mut failed = false;
        let fetch = |url: &str| -> Result<String, Box<dyn std::error::Error>> {
            Ok(AGENT.get(url).call()?.body_mut().read_to_string()?)
        };
        match fetch("https://api.invidious.io/instances.json?sort_by=type,users")
            .and_then(|json| Ok(voucher_ledger::instances::invidious(&json)?))
        {
            Ok(domains) if !domains.is_empty() => {
                LISTS.lock().unwrap().insert("invidious".into(), domains);
            }
            Ok(_) => {
                eprintln!("invidious list came back empty; keeping the last one");
                failed = true;
            }
            Err(error) => {
                eprintln!("invidious list: {error}");
                failed = true;
            }
        }
        match fetch(
            "https://raw.githubusercontent.com/TeamPiped/documentation/main/content/docs/public-instances/index.md",
        ) {
            Ok(markdown) => match voucher_ledger::instances::piped(&markdown) {
                domains if !domains.is_empty() => {
                    LISTS.lock().unwrap().insert("piped".into(), domains);
                }
                _ => {
                    eprintln!("piped list came back empty; keeping the last one");
                    failed = true;
                }
            },
            Err(error) => {
                eprintln!("piped list: {error}");
                failed = true;
            }
        }
        let lists = LISTS.lock().unwrap().clone();
        if let Err(error) = replace(path, &json(&lists)) {
            eprintln!("{}: {error}", path.display());
        }
        ledger.lock().unwrap().set_lists(lists);
        let minutes = if failed { 10 } else { 24 * 60 };
        thread::sleep(Duration::from_secs(minutes * 60));
    }
}

/// The last thing that went wrong with each polled source, cleared when a
/// poll succeeds. Shown in the app as "sign-in expired" and the like.
static SOURCE_ERRORS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Test-only fault switches (`/test/fault`), off until a test Ledger turns
/// one on; they reset when the Ledger restarts.
static FAULTS: Mutex<Faults> = Mutex::new(Faults::new());

/// Requests for the status, held until it changes.
static HELD: held::Held = held::Held::new();

/// What `state.json` holds, so what changed nothing doesn't write it again.
static SAVED: Mutex<String> = Mutex::new(String::new());

fn answer_held_forever(ledger: &Mutex<Ledger>, state_path: &Path) {
    loop {
        for request in HELD.due() {
            let mut ledger = ledger.lock().unwrap();
            let body = status_json(&mut ledger, Timestamp::now());
            save(&ledger, state_path);
            drop(ledger);
            let response = Response::from_string(body)
                .with_header(Header::from_bytes("Content-Type", "application/json").unwrap());
            let _ = request.respond(response);
        }
    }
}

/// Says whether that's a new problem, or a changed one.
fn note_poll(source: &str, result: &Result<(), String>) -> bool {
    let mut errors = SOURCE_ERRORS.lock().unwrap();
    match result {
        Ok(()) => {
            errors.remove(source);
            false
        }
        Err(problem) => {
            errors.insert(source.to_string(), problem.clone()).as_ref() != Some(problem)
        }
    }
}

/// A short, user-facing name for a polling failure.
fn describe_poll_error(error: &(dyn std::error::Error + 'static)) -> String {
    match error.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(401 | 403)) => "sign-in expired".into(),
        Some(ureq::Error::StatusCode(code)) => format!("the service answered {code}"),
        Some(_) => "can't reach the service".into(),
        None if error.is::<NotConnected>() => "not connected".into(),
        None => "unexpected reply".into(),
    }
}

/// The access code: from VOUCHER_ACCESS_CODE, or the data folder's
/// access.code. A brand-new Ledger creates one; a Ledger set up before codes
/// existed keeps running without one until a code is put there.
fn load_or_create_access_code(data_dir: &Path) -> Option<String> {
    if let Some(code) = env::var("VOUCHER_ACCESS_CODE")
        .ok()
        .filter(|c| !c.trim().is_empty())
    {
        return Some(code.trim().to_string());
    }
    let file = data_dir.join("access.code");
    if let Some(code) = read_if_there(&file).map(|bytes| text(bytes, &file)) {
        return Some(code.trim().to_string()).filter(|c| !c.is_empty());
    }
    if data_dir.join("state.json").exists() {
        eprintln!(
            "warning: no access code; anyone who can reach this Ledger can use it. Put one in {}",
            file.display()
        );
        return None;
    }
    let code = voucher_ledger::access::new_code();
    fs::write(&file, format!("{code}\n")).expect("write access.code");
    restrict_to_owner(&file);
    eprintln!(
        "created access code {code} (also in {}); enter it when connecting a device",
        file.display()
    );
    Some(code)
}

/// The coach code: from VOUCHER_COACH_CODE, or the data folder's
/// access.coach.code. There is none unless asked for: an empty
/// access.coach.code asks, and the Ledger fills it with a fresh code. One
/// the same as the access code is ignored, since it would grant everything.
fn load_coach_code(data_dir: &Path, access_code: Option<&str>) -> Option<String> {
    let file = data_dir.join("access.coach.code");
    let code = match env::var("VOUCHER_COACH_CODE")
        .ok()
        .filter(|c| !c.trim().is_empty())
    {
        Some(code) => code.trim().to_string(),
        None => {
            let saved = fs::read_to_string(&file).ok()?;
            let saved = saved.trim().to_string();
            if saved.is_empty() {
                let code = voucher_ledger::access::new_code();
                fs::write(&file, format!("{code}\n")).expect("write access.coach.code");
                restrict_to_owner(&file);
                eprintln!(
                    "created coach code {code} in {}: it reads, and sets goals, Markers, and the Daily goal, nothing else",
                    file.display()
                );
                code
            } else {
                saved
            }
        }
    };
    if access_code.is_none() {
        eprintln!(
            "warning: a coach code without an access code limits nothing; every request is allowed"
        );
        return None;
    }
    if Some(code.as_str()) == access_code {
        eprintln!("warning: the coach code is the access code, so it is ignored");
        return None;
    }
    Some(code)
}

fn handle(mut request: Request, ledger: &Mutex<Ledger>, state_path: &Path, config: &Config) {
    let header = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .map(|h| h.value.as_str().to_string());
    let access = if request.url() == "/key" {
        Some(Access::Full)
    } else {
        voucher_ledger::access::access(
            config.access_code.as_deref(),
            config.coach_code.as_deref(),
            header.as_deref(),
        )
    };
    let Some(access) = access else {
        let reply = Response::from_string(json(&Message {
            message: "access code missing or wrong",
        }))
        .with_status_code(401)
        .with_header(Header::from_bytes("Content-Type", "application/json").unwrap());
        let _ = request.respond(reply);
        return;
    };
    let url = request.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    // The coach code: refused here unless it's a read, a goal, or a
    // hand-written Marker; a `/change` is checked once its body is read,
    // below.
    let method = request.method().as_str().to_string();
    if access == Access::Coach
        && path != "/change"
        && !voucher_ledger::access::coach_allows(&method, path, false)
    {
        let _ = request.respond(coach_refused());
        return;
    }
    let forced = FAULTS
        .lock()
        .unwrap()
        .reply(request.method().as_str(), path);
    if let Some((status, body)) = forced {
        let reply = Response::from_string(body)
            .with_status_code(status)
            .with_header(Header::from_bytes("Content-Type", "application/json").unwrap());
        let _ = request.respond(reply);
        return;
    }
    // Read before the lock: a device that stops halfway through sending
    // holds up only its own request, never everyone else's.
    let body = if *request.method() == Method::Get {
        None
    } else {
        read_body(&mut request)
    };
    let mut ledger = ledger.lock().unwrap();
    // Taken under the lock, so requests act in the order they're applied.
    let now = Timestamp::now();
    // `GET /status?revision=<the last one seen>&wait=<seconds>`: no answer
    // until the Ledger moves on from that revision, or the wait is up.
    if method == "GET"
        && path == "/status"
        && let (Some(Some(wait)), Some(seen)) = (number(query, "wait"), param(query, "revision"))
    {
        // A change due by now has happened, whoever looks first.
        ledger.settings(now);
        if ledger.revision() == seen {
            match HELD.hold(request, seen.to_string(), Duration::from_secs(wait.into())) {
                Some(back) => request = back,
                None => return,
            }
        }
    }
    let mut content_type = "application/json";
    let (status, body) = match (request.method(), path) {
        (Method::Get, "/status") => (200, status_json(&mut ledger, now)),
        (Method::Get, "/unlock") => match ledger.current_unlock(now) {
            Some(unlock) => (200, json(unlock)),
            None => (
                404,
                json(&Message {
                    message: "no Unlock is running",
                }),
            ),
        },
        // `?count=3` tears three Vouchers at once; no count means one.
        // `?id=` names this tear, so asking again after a lost reply gets
        // the same answer instead of spending again.
        (Method::Post, "/redeem") => match number(query, "count").unwrap_or(Some(1)) {
            Some(count) => {
                let id = param(query, "id").filter(|id| !id.is_empty() && id.len() <= 64);
                let redeemed = match id {
                    Some(id) => ledger.redeem_once(id, count, now),
                    None => ledger.redeem_many(count, now),
                };
                match redeemed {
                    Ok(redeemed) => (200, json(&redeemed)),
                    Err(refusal) => (409, json(&refusal)),
                }
            }
            None => (
                400,
                json(&Message {
                    message: "count is not a number",
                }),
            ),
        },
        // One Day's totals and log, by its date: `?date=2026-10-06`.
        (Method::Get, "/day") => match param(query, "date").and_then(|d| d.parse().ok()) {
            Some(day) => (200, json(&ledger.day(day, now))),
            None => (
                400,
                json(&Message {
                    message: "date is missing or not YYYY-MM-DD",
                }),
            ),
        },
        // The last `?days=` Days' totals (default 84, twelve weeks), oldest first.
        (Method::Get, "/history") => match number(query, "days").unwrap_or(Some(84)) {
            Some(days) => (200, json(&ledger.history(days.min(HISTORY_DAYS_MAX), now))),
            None => (
                400,
                json(&Message {
                    message: "days is not a number",
                }),
            ),
        },
        // With the change as its body, only that change is cancelled: one
        // that has moved or gone is a 409, so the app looks again.
        // A body that can't be read or isn't a change cancels nothing.
        (Method::Post, "/cancel") => {
            let expected = match body.as_deref() {
                None => Err(()),
                Some(body) if body.trim().is_empty() => Ok(None),
                Some(body) => serde_json::from_str::<Change>(body)
                    .map(Some)
                    .map_err(|_| ()),
            };
            match (number(query, "index"), expected) {
                (_, Err(())) => (
                    400,
                    json(&Message {
                        message: "the body isn't a change",
                    }),
                ),
                (Some(Some(index)), Ok(Some(change)))
                    if ledger.cancel_pending_of(index as usize, &change, now) =>
                {
                    (200, status_json(&mut ledger, now))
                }
                (Some(Some(_)), Ok(Some(_))) => (
                    409,
                    json(&Message {
                        message: "that change isn't waiting there any more",
                    }),
                ),
                (Some(Some(index)), Ok(None)) if ledger.cancel_pending(index as usize, now) => {
                    (200, status_json(&mut ledger, now))
                }
                _ => (
                    404,
                    json(&Message {
                        message: "no pending change at that index",
                    }),
                ),
            }
        }
        // Ends the grace period after setup early. Only ever stricter.
        (Method::Post, "/grace/end") => {
            ledger.end_grace();
            (200, status_json(&mut ledger, now))
        }
        // A device's Distraction minutes for a Day, per app and clock hour.
        (Method::Post, "/usage") => {
            let parsed = read_json::<UsageReport>(&body);
            let parsed = parsed.map(|u| {
                // Focus stretches and blocked opens ride along with the
                // minutes. A device that measures no Distraction (the
                // Windows tray) leaves `apps` out and sends only its stretches.
                let extras = u.stretches.is_some() || u.opens.is_some();
                let opens = u.opens.map(|o| (o, u.walked.unwrap_or(0)));
                let kept = match u.apps {
                    Some(apps) => {
                        ledger.report_usage_in_lists(&u.device, u.day, apps, u.lists, now)
                    }
                    None => extras || u.timed_stretches.is_some(),
                };
                let kept = kept
                    && (!extras
                        || ledger.report_focus_and_opens(
                            &u.device,
                            u.day,
                            u.stretches,
                            opens,
                            now,
                        ));
                let kept = kept
                    && u.timed_stretches.is_none_or(|list| {
                        ledger.report_timed_stretches(&u.device, u.day, list, now)
                    });
                kept && u.distraction_spans.is_none_or(|spans| {
                    ledger.report_distraction_spans(&u.device, u.day, spans, now)
                })
            });
            match parsed {
                Some(true) => (200, json(&Message { message: "kept" })),
                Some(false) => (
                    400,
                    json(&Message {
                        message: "only today and yesterday, at most 24 hours of at most 60 minutes",
                    }),
                ),
                None => (
                    400,
                    json(&Message {
                        message: "body is not a usage report",
                    }),
                ),
            }
        }
        // A device's minutes in every app for a Day, for the All apps view.
        (Method::Post, "/apps") => match read_json::<AppReport>(&body) {
            Some(report) => {
                let zone = ledger.settings(now).time_zone.clone();
                keep_apps(config, report, ledger.today(now).day, &zone)
            }
            None => (
                400,
                json(&Message {
                    message: "body is not an app report",
                }),
            ),
        },
        // Every device's Days of it as one, both ends included:
        // `?from=2026-12-01&to=2026-12-31`. Vouchers from before that ask for
        // one device's, with `&device=<id>`.
        (Method::Get, "/apps") => match (
            param(query, "device"),
            param(query, "from").and_then(|d| d.parse().ok()),
            param(query, "to").and_then(|d| d.parse().ok()),
        ) {
            (device, Some(from), Some(to)) => match (load_apps(config), device) {
                (Ok(time), None) => (
                    200,
                    json(&time.together(from, to, &ledger.settings(now).time_zone)),
                ),
                (Ok(time), Some(device)) => {
                    let today = ledger.today(now).day;
                    (
                        200,
                        json(&time.of_device(&decoded(device), from, to, today)),
                    )
                }
                (Err(failed), _) => failed,
            },
            _ => (
                400,
                json(&Message {
                    message: "needs from and to as YYYY-MM-DD",
                }),
            ),
        },
        // The phone's running total of minutes for a Workout or Focus source.
        (Method::Post, "/report") => {
            let parsed = read_json::<Report>(&body);
            match parsed {
                Some(r) => (
                    200,
                    json(&ledger.report_from(
                        r.device.as_deref().unwrap_or(""),
                        &r.source,
                        r.day,
                        r.minutes,
                        r.title.as_deref(),
                        now,
                    )),
                ),
                None => (
                    400,
                    json(&Message {
                        message: "body is not a report",
                    }),
                ),
            }
        }
        // One kept plan, from the device that checked in to it (ADR 0024).
        (Method::Post, "/plan") => match read_json::<KeptPlan>(&body) {
            Some(p) => (200, json(&ledger.report_plan(&p.source, &p.id, p.begin, p.end, p.checked_in, now))),
            None => (
                400,
                json(&Message {
                    message: "body is not a plan",
                }),
            ),
        },
        // A new API token for a task source, from the app's Reconnect button.
        (Method::Post, "/token") => {
            let parsed = read_json::<NewToken>(&body);
            let file = parsed.as_ref().and_then(|t| match t.source.as_str() {
                "todoist" => Some(&config.todoist_token_file),
                "clickup" => Some(&config.clickup_token_file),
                _ => None,
            });
            match (parsed, file) {
                (Some(new), Some(file)) if !new.token.trim().is_empty() => {
                    if let Some(folder) = file.parent() {
                        fs::create_dir_all(folder).expect("create the token folder");
                    }
                    fs::write(file, new.token.trim()).expect("write the token file");
                    restrict_to_owner(file);
                    SOURCE_ERRORS.lock().unwrap().remove(&new.source);
                    (
                        200,
                        json(&Message {
                            message: "saved; it is used from the next check",
                        }),
                    )
                }
                _ => (
                    400,
                    json(&Message {
                        message: "body must name todoist or clickup and carry a token",
                    }),
                ),
            }
        }
        // First-run setup: changes apply at once until `finish` closes setup.
        (Method::Post, "/setup") => {
            let parsed = read_json::<Setup>(&body);
            match parsed.map(|s| ledger.setup(s.changes, s.finish, now)) {
                Some(true) => (200, status_json(&mut ledger, now)),
                Some(false) => (
                    409,
                    json(&Message {
                        message: "setup is finished; changes now go through /change",
                    }),
                ),
                None => (
                    400,
                    json(&Message {
                        message: "body is not a setup",
                    }),
                ),
            }
        }
        // An Enforcer saying it is running: `?device=`. Silences become Gaps.
        (Method::Post, "/check-in") => match param(query, "device") {
            Some(device) if !device.is_empty() => {
                ledger.check_in(device, now);
                (200, json(&Message { message: "seen" }))
            }
            _ => (
                400,
                json(&Message {
                    message: "device is missing",
                }),
            ),
        },
        // Dated notes on the timeline, oldest first.
        (Method::Get, "/markers") => (200, json(&ledger.markers())),
        // A hand-written Marker: {"text": …, "at"?: timestamp}.
        (Method::Post, "/marker") => match read_json::<NewMarker>(&body) {
            Some(m) => match ledger.add_marker(&m.text, m.at, now) {
                Some(marker) => (200, json(&marker)),
                None => (
                    400,
                    json(&Message {
                        message: "a Marker needs 1 to 200 characters and a moment not in the future",
                    }),
                ),
            },
            None => (
                400,
                json(&Message {
                    message: "body is not a Marker",
                }),
            ),
        },
        // Removes a hand-written Marker: `?at=<timestamp>`.
        (Method::Post, "/marker/remove") => {
            match param(query, "at").and_then(|a| a.replace("%3A", ":").parse().ok()) {
                Some(at) if ledger.remove_marker(at) => (200, json(&ledger.markers())),
                _ => (
                    404,
                    json(&Message {
                        message: "no hand-written Marker at that moment",
                    }),
                ),
            }
        }
        // The Curfew question: {"day": "2026-10-09", "verdict": "yes" | "mostly" | "no" | null}.
        (Method::Post, "/verdict") => match read_json::<NewVerdict>(&body) {
            Some(v) if ledger.set_verdict(v.day, v.verdict, now) => {
                (200, json(&Message { message: "kept" }))
            }
            _ => (
                400,
                json(&Message {
                    message: "needs a day from the last week and yes, mostly, no, or null",
                }),
            ),
        },
        // "How was your energy today?": {"day": "2026-10-09", "energy": 1 to 5 | null}.
        // Deprecated 2026-10-11: the app no longer asks, but older apps may
        // still send answers, so it keeps taking them.
        (Method::Post, "/energy") => match read_json::<NewEnergy>(&body) {
            Some(e) if ledger.set_energy(e.day, e.energy, now) => {
                (200, json(&Message { message: "kept" }))
            }
            _ => (
                400,
                json(&Message {
                    message: "needs a day from the last week and 1 to 5, or null",
                }),
            ),
        },
        // A device's Health Connect sleep sessions that ended at or after
        // `since`: {"device", "since", "sessions": [{start, end, asleep, stages, origin}]}.
        (Method::Post, "/sleep") => match read_json::<SleepReport>(&body) {
            Some(r) if ledger.report_sleep(&r.device, r.since, r.sessions.clone(), now) => {
                (200, json(&Message { message: "kept" }))
            }
            Some(_) => (
                400,
                json(&Message {
                    message: "a session must end after it starts, last at most a day, and not sleep longer than it lasts",
                }),
            ),
            None => (
                400,
                json(&Message {
                    message: "body is not a sleep report",
                }),
            ),
        },
        // Which calendars count, and the device that reports them.
        (Method::Get, "/calendars") => (200, json(ledger.calendars())),
        // A choice of calendars made on a device, which then reports them:
        // {"device", "calendars": [{account, name, color?}]}.
        (Method::Post, "/calendars") => match read_json::<NewCalendars>(&body) {
            Some(c) if ledger.choose_calendars(&c.device, c.calendars.clone()) => {
                (200, json(ledger.calendars()))
            }
            _ => (
                400,
                json(&Message {
                    message: "needs a device and calendars with names",
                }),
            ),
        },
        // The reporting device's timed events for some Days, times only:
        // {"device", "from": "2026-04-11", "to": "2026-10-11", "events": [[start, end], …]}.
        (Method::Post, "/calendar") => match read_json::<CalendarReport>(&body) {
            Some(r) => match ledger.report_calendar(&r.device, r.from, r.to, &r.events, now) {
                Ok(days) => (200, json(&serde_json::json!({ "days": days }))),
                Err(refusal) => (409, json(&refusal)),
            },
            None => (
                400,
                json(&Message {
                    message: "body is not a calendar report",
                }),
            ),
        },
        // Why the Unlock just now happened: {"reason": "bored"}.
        (Method::Post, "/reason") => match read_json::<NewReason>(&body) {
            Some(r) if ledger.add_reason(&r.reason, now) => {
                (200, json(&Message { message: "kept" }))
            }
            _ => (
                400,
                json(&Message {
                    message: "a reason is 1 to 40 characters",
                }),
            ),
        },
        // Every Day as CSV, one row each.
        (Method::Get, "/export/days.csv") => {
            content_type = "text/csv; charset=utf-8";
            (200, ledger.days_csv(now))
        }
        // Every Day and Marker, and the settings, as JSON.
        (Method::Get, "/export.json") => (200, json(&ledger.export_json(now))),
        // The public key, for a device connecting for the first time.
        (Method::Get, "/key") => (200, json(&ledger.public_key())),
        // `?id=youtube`: a premade blocklist as shipped, so the app can say
        // what Reset would change before it's sent.
        (Method::Get, "/premade") => match param(query, "id").and_then(voucher_ledger::premade_blocklist) {
            Some(list) => (200, json(&list)),
            None => (
                404,
                json(&Message {
                    message: "no premade blocklist has that id",
                }),
            ),
        },
        (Method::Post, "/change") => {
            let parsed = read_json::<Change>(&body);
            match parsed {
                Some(change)
                    if access == Access::Coach
                        && !voucher_ledger::access::coach_allows(
                            "POST",
                            "/change",
                            matches!(change, Change::DailyGoal(_)),
                        ) =>
                {
                    drop(ledger);
                    let _ = request.respond(coach_refused());
                    return;
                }
                Some(change) => (200, json(&ledger.request(change, now))),
                None => (
                    400,
                    json(&Message {
                        message: "body is not a Change",
                    }),
                ),
            }
        }
        // Every goal, the Daily goal first (see voucher_ledger::goals).
        (Method::Get, "/goals") => (200, json(&ledger.goals(now))),
        // Adds a goal, or edits one with its id: {"id"?, "measure",
        // "direction", "target", "period"}. The Daily goal changes through
        // /change instead. Answers every goal.
        (Method::Post, "/goal") => match read_json::<NewGoal>(&body) {
            Some(goal) => match ledger.save_goal(goal, now) {
                Ok(_) => (200, json(&ledger.goals(now))),
                Err(refusal) => (409, json(&GoalRefused::new(refusal))),
            },
            None => (
                400,
                json(&Message {
                    message: "body is not a goal",
                }),
            ),
        },
        // Removes a goal: {"id"}. Answers every goal left.
        (Method::Post, "/goal/remove") => match read_json::<FindingId>(&body) {
            Some(g) => match ledger.remove_goal(&g.id) {
                Ok(()) => (200, json(&ledger.goals(now))),
                Err(GoalRefusal::Unknown) => (404, json(&GoalRefused::new(GoalRefusal::Unknown))),
                Err(refusal) => (409, json(&GoalRefused::new(refusal))),
            },
            None => (
                400,
                json(&Message {
                    message: "body is not a goal's id",
                }),
            ),
        },
        // Insights: the findings dismissed from the card, and every Experiment.
        (Method::Get, "/insights") => (
            200,
            json(&serde_json::json!({
                "dismissed": ledger.dismissed(),
                "experiments": ledger.experiments(),
            })),
        ),
        // Hides a finding until it changes a lot: {"id", "kind", "value"}.
        (Method::Post, "/insights/dismiss") => match read_json::<NewDismissal>(&body) {
            Some(d) if ledger.dismiss(&d.id, &d.kind, d.value, now) => {
                (200, json(ledger.dismissed()))
            }
            _ => (
                400,
                json(&Message {
                    message: "a dismissal needs an id, a kind, and a finite value",
                }),
            ),
        },
        // Shows a dismissed finding again: {"id"}.
        (Method::Post, "/insights/undismiss") => match read_json::<FindingId>(&body) {
            Some(d) if ledger.undismiss(&d.id) => (200, json(ledger.dismissed())),
            _ => (
                404,
                json(&Message {
                    message: "no finding dismissed by that id",
                }),
            ),
        },
        // Starts an Experiment: {"change", "text", "measure", "finding"}. The
        // change applies as any rule change does, and its Marker carries the text.
        (Method::Post, "/experiment") => match read_json::<NewExperiment>(&body) {
            Some(e) => {
                match ledger.start_experiment(e.change, &e.text, &e.measure, &e.finding, now) {
                    Ok(experiment) => (200, json(&experiment)),
                    Err(refusal) => (409, json(&Refused { refused: refusal })),
                }
            }
            None => (
                400,
                json(&Message {
                    message: "body is not an Experiment",
                }),
            ),
        },
        // An Experiment's verdict, from an app, once its verdict Day has come:
        // {"id", "title", "text", "outcome", "back"}.
        (Method::Post, "/experiment/verdict") => {
            match read_json::<ExperimentJudged>(&body) {
                Some(v) => match ledger
                    .judge_experiment(v.id, &v.title, &v.text, &v.outcome, &v.back, now)
                {
                    Ok(experiment) => (200, json(&experiment)),
                    Err(refusal) => (409, json(&Refused { refused: refusal })),
                },
                None => (
                    400,
                    json(&Message {
                        message: "body is not a verdict",
                    }),
                ),
            }
        }
        // Keep it, Go back, or end early: {"id", "keep"}. Undoing is a rule
        // change like any other, so undoing a Tightening waits for the morning.
        (Method::Post, "/experiment/end") => match read_json::<EndExperiment>(&body) {
            Some(e) => match ledger.end_experiment(e.id, e.keep, now) {
                Ok((experiment, effect)) => (
                    200,
                    json(&serde_json::json!({ "experiment": experiment, "effect": effect })),
                ),
                Err(refusal) => (409, json(&Refused { refused: refusal })),
            },
            None => (
                400,
                json(&Message {
                    message: "body is not an Experiment's end",
                }),
            ),
        },
        // Off unless VOUCHER_TEST_TASKS=1: lets a test Ledger earn task
        // Vouchers without Todoist or ClickUp. It grants nothing `/report`
        // can't already, to anyone holding the access code.
        // Also test-only: Vouchers straight into the Bank, with no earning
        // behind them (no Log entry, no Day score), e.g. to try a Redemption
        // in an hour that earned nothing.
        // Test-only: restarts the grace period, as if setup had just finished.
        (Method::Post, "/test/grace") if config.test_tasks => {
            ledger.start_grace(now);
            (200, status_json(&mut ledger, now))
        }
        // Test-only: turns one fault on or off, `?mode=garbled&on=1`, so the
        // app's error notices can be checked on demand. GET lists those on.
        (Method::Post, "/test/fault") if config.test_tasks => {
            let fault = param(query, "mode").and_then(Fault::parse);
            let on = match param(query, "on") {
                Some("1") => Some(true),
                Some("0") => Some(false),
                _ => None,
            };
            match (fault, on) {
                (Some(fault), Some(on)) => {
                    let mut faults = FAULTS.lock().unwrap();
                    faults.set(fault, on);
                    (200, json(&faults.names()))
                }
                _ => (
                    400,
                    json(&Message {
                        message: "needs mode=<fault> and on=1 or on=0",
                    }),
                ),
            }
        }
        (Method::Get, "/test/fault") if config.test_tasks => {
            (200, json(&FAULTS.lock().unwrap().names()))
        }
        (Method::Post, "/test/credit") if config.test_tasks => {
            let count = query
                .split('&')
                .find_map(|p| p.strip_prefix("count="))
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
            (200, json(&ledger.credit(count, now)))
        }
        // Test-only: what a task manager shows of its time blocks now, as
        // its poller would pass them on: {"source", "blocks": [{task, start,
        // minutes}]}, every block from `from` to `until` (default: now to a
        // day on).
        (Method::Post, "/test/plan") if config.test_tasks => {
            match read_json::<TestPlan>(&body) {
                Some(p) => {
                    let covers = (
                        p.from.unwrap_or(now),
                        p.until.unwrap_or_else(|| {
                            now.saturating_add(jiff::SignedDuration::from_hours(24))
                                .unwrap_or(now)
                        }),
                    );
                    let changed = ledger.plan(&p.source, &p.blocks, covers, now);
                    (200, json(&serde_json::json!({ "changed": changed })))
                }
                None => (
                    400,
                    json(&Message {
                        message: "body is not a test plan",
                    }),
                ),
            }
        }
        (Method::Post, "/test/complete") if config.test_tasks => {
            let parsed = read_json::<TestTask>(&body);
            match parsed {
                Some(t) => {
                    let task = voucher_ledger::Completion {
                        // A given id finishes that test task (and marks its
                        // time block done); none makes a new one each time.
                        task: format!(
                            "{}:{}",
                            t.source,
                            t.id.unwrap_or_else(|| format!("test-{}", now.as_nanosecond()))
                        ),
                        title: t.title,
                        at: now,
                        minutes: t.minutes,
                    };
                    (200, json(&ledger.record(&[task], now)))
                }
                None => (
                    400,
                    json(&Message {
                        message: "body is not a test task",
                    }),
                ),
            }
        }
        _ => (
            404,
            json(&Message {
                message: "unknown endpoint",
            }),
        ),
    };
    save(&ledger, state_path);
    drop(ledger);
    let content_type = Header::from_bytes("Content-Type", content_type).unwrap();
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(content_type);
    let _ = request.respond(response);
}

/// Reads `name=<number>` from a query string: None if it is absent,
/// Some(None) if it is there but not a number.
fn number(query: &str, name: &str) -> Option<Option<u32>> {
    param(query, name).map(|value| value.parse().ok())
}

/// Undoes a query value's %XX: a PC's name, its id here, can hold any letter.
fn decoded(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = value.get(i + 1..i + 3).filter(|_| bytes[i] == b'%');
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads `name=<value>` from a query string.
fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
}

#[derive(serde::Deserialize)]
struct Setup {
    #[serde(default)]
    changes: Vec<Change>,
    #[serde(default)]
    finish: bool,
}

#[derive(serde::Deserialize)]
struct NewToken {
    source: String,
    token: String,
}

#[derive(serde::Deserialize)]
struct TestTask {
    /// "todoist" or "clickup".
    source: String,
    title: String,
    /// The task's id within its service; a new one each time if left out.
    #[serde(default)]
    id: Option<String>,
    /// Its task minutes; one Voucher's worth at the default rate if left out.
    #[serde(default = "test_task_minutes")]
    minutes: u32,
}

fn test_task_minutes() -> u32 {
    voucher_ledger::TASK_MINUTES
}

#[derive(serde::Deserialize)]
struct TestPlan {
    /// "todoist" or "clickup".
    source: String,
    #[serde(default)]
    blocks: Vec<Scheduled>,
    from: Option<Timestamp>,
    until: Option<Timestamp>,
}

#[derive(serde::Deserialize)]
struct UsageReport {
    /// Which device measured this; each device's latest report stands.
    device: String,
    day: jiff::civil::Date,
    /// Minutes per clock hour (midnight first), per app. Left out by a
    /// device that measures no Distraction time.
    #[serde(default)]
    apps: Option<std::collections::BTreeMap<String, Vec<u32>>>,
    /// The blocklist id each app is on, where the device knows it.
    #[serde(default)]
    lists: std::collections::BTreeMap<String, String>,
    /// Each unbroken stretch in a focus app this Day, in minutes.
    #[serde(default)]
    stretches: Option<Vec<u32>>,
    /// The same stretches, each with when it started and its source. Added
    /// 2026-10-11; Enforcers send both, so an older Ledger still gets the
    /// lengths (it ignores this field).
    #[serde(default)]
    timed_stretches: Option<Vec<voucher_ledger::Stretch>>,
    /// When Distraction apps and sites were in use this Day, [from, to].
    /// Added 2026-10-11, alongside the minutes per hour in `apps`.
    #[serde(default)]
    distraction_spans: Option<Vec<(jiff::Timestamp, jiff::Timestamp)>>,
    /// Opens of a blocked app this Day, and how many ended without an Unlock.
    #[serde(default)]
    opens: Option<u32>,
    #[serde(default)]
    walked: Option<u32>,
}

#[derive(serde::Deserialize)]
struct Report {
    /// Which device measured this; each keeps its own running total.
    #[serde(default)]
    device: Option<String>,
    source: String,
    day: jiff::civil::Date,
    minutes: u32,
    #[serde(default)]
    title: Option<String>,
}

/// One kept plan: its id (the same on every device), start, and end, and
/// when the device checked in (a device older than 2026-12-25 doesn't say).
#[derive(serde::Deserialize)]
struct KeptPlan {
    source: String,
    id: String,
    begin: jiff::Timestamp,
    end: jiff::Timestamp,
    #[serde(default)]
    checked_in: Option<jiff::Timestamp>,
}

#[derive(serde::Deserialize)]
struct NewMarker {
    text: String,
    at: Option<Timestamp>,
}

#[derive(serde::Deserialize)]
struct NewDismissal {
    id: String,
    kind: String,
    value: f64,
}

#[derive(serde::Deserialize)]
struct FindingId {
    id: String,
}

#[derive(serde::Deserialize)]
struct NewExperiment {
    change: Change,
    text: String,
    measure: String,
    #[serde(default)]
    finding: String,
}

#[derive(serde::Deserialize)]
struct ExperimentJudged {
    id: u32,
    title: String,
    #[serde(default)]
    text: String,
    outcome: String,
    #[serde(default)]
    back: String,
}

#[derive(serde::Deserialize)]
struct EndExperiment {
    id: u32,
    keep: bool,
}

/// A goal the Ledger turned down, why, and in words.
#[derive(Serialize)]
struct GoalRefused {
    refused: GoalRefusal,
    message: String,
}

impl GoalRefused {
    fn new(refused: GoalRefusal) -> Self {
        GoalRefused {
            refused,
            message: refused.message(),
        }
    }
}

/// What the coach code gets for anything outside its scope.
fn coach_refused() -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(json(&Message {
        message: "the coach code may only read, set goals and Markers, and change the Daily goal",
    }))
    .with_status_code(403)
    .with_header(Header::from_bytes("Content-Type", "application/json").unwrap())
}

/// An Experiment request the Ledger turned down, and why.
#[derive(Serialize)]
struct Refused {
    refused: voucher_ledger::ExperimentRefusal,
}

#[derive(serde::Deserialize)]
struct NewVerdict {
    day: jiff::civil::Date,
    verdict: Option<voucher_ledger::Verdict>,
}

#[derive(serde::Deserialize)]
struct NewReason {
    reason: String,
}

/// Deprecated with `POST /energy`.
#[derive(serde::Deserialize)]
struct NewEnergy {
    day: jiff::civil::Date,
    energy: Option<u8>,
}

#[derive(serde::Deserialize)]
struct SleepReport {
    device: String,
    since: Timestamp,
    #[serde(default)]
    sessions: Vec<voucher_ledger::SleepSession>,
}

#[derive(serde::Deserialize)]
struct NewCalendars {
    device: String,
    #[serde(default)]
    calendars: Vec<voucher_ledger::CalendarId>,
}

#[derive(serde::Deserialize)]
struct CalendarReport {
    device: String,
    from: jiff::civil::Date,
    to: jiff::civil::Date,
    #[serde(default)]
    events: Vec<(Timestamp, Timestamp)>,
}

/// A request's body, or None if it couldn't be read whole. Bodies past
/// 32 MiB are cut short, so they don't parse.
fn read_body(request: &mut Request) -> Option<String> {
    let mut body = String::new();
    let reader: &mut dyn std::io::Read = request.as_reader();
    std::io::Read::read_to_string(&mut std::io::Read::take(reader, 32 << 20), &mut body).ok()?;
    Some(body)
}

/// A request's body as JSON, or None if it isn't `T`.
fn read_json<T: serde::de::DeserializeOwned>(body: &Option<String>) -> Option<T> {
    serde_json::from_str(body.as_deref()?).ok()
}

#[derive(Serialize)]
struct Message {
    message: &'static str,
}

fn status_json(ledger: &mut Ledger, now: Timestamp) -> String {
    #[derive(Serialize)]
    struct Status<'a> {
        bank: u32,
        curfew_active: bool,
        unlock: Option<voucher_ledger::Redeemed>,
        settings: Settings,
        pending: &'a [(Change, Timestamp)],
        today: DaySummary,
        source_errors: BTreeMap<String, String>,
        /// What Enforcers block outside an Unlock.
        blocked: voucher_ledger::Blocked,
        setup_complete: bool,
        /// When each Enforcer last checked in.
        last_seen: BTreeMap<String, Timestamp>,
        /// The first Day with any history, where Trends stops scrolling back.
        first_day: jiff::civil::Date,
        /// The oldest Day whose hour-by-hour log is still kept.
        log_first_day: jiff::civil::Date,
        /// Minutes a tear now could still add before Curfew starts.
        room_before_curfew: u32,
        /// While the grace period after setup runs, when it ends.
        grace_until: Option<Timestamp>,
        /// Which calendars count, and the device that reports them.
        calendars: voucher_ledger::CalendarChoice,
        /// Experiments running or waiting for Keep it or Go back: the phone
        /// raises one notification for each verdict that's in.
        experiments: Vec<voucher_ledger::Experiment>,
        /// Differs once anything has changed, for `?revision=&wait=`.
        revision: String,
    }
    let settings = ledger.settings(now).clone();
    let unlock = ledger.current_unlock(now).cloned();
    let bank = ledger.bank();
    let curfew_active = ledger.curfew_active(now);
    let today = ledger.today(now);
    let mut blocked = ledger.blocked(now);
    // Maintained lists stay named, and their current domains follow them.
    let lists = LISTS.lock().unwrap();
    let named: Vec<String> = blocked
        .sites
        .iter()
        .filter_map(|s| s.strip_prefix("list:").map(String::from))
        .collect();
    for name in named {
        blocked
            .sites
            .extend(lists.get(&name).into_iter().flatten().cloned());
    }
    drop(lists);
    // A list's domain is blocked even where a blocklist allows it.
    let sites = &blocked.sites;
    blocked.allowed_sites.retain(|s| !sites.contains(s));
    let setup_complete = ledger.setup_complete();
    let last_seen = ledger.last_seen().clone();
    let first_day = ledger.first_day(now);
    let log_first_day = ledger.log_first_day(now);
    let room_before_curfew = ledger.room_before_curfew(now);
    let grace_until = ledger.grace_until(now);
    let calendars = ledger.calendars().clone();
    let experiments = ledger.open_experiments();
    let task_services = settings
        .sources
        .values()
        .filter(|s| s.kind == SourceKind::Tasks)
        .flat_map(|s| s.packages.iter().cloned());
    let source_errors = FAULTS
        .lock()
        .unwrap()
        .source_errors(SOURCE_ERRORS.lock().unwrap().clone(), task_services);
    let revision = ledger.revision();
    json(&Status {
        bank,
        curfew_active,
        unlock,
        settings,
        pending: ledger.pending(now),
        today,
        source_errors,
        blocked,
        setup_complete,
        last_seen,
        first_day,
        log_first_day,
        room_before_curfew,
        grace_until,
        calendars,
        experiments,
        revision,
    })
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("responses always serialize")
}

/// If the state changed since it was last written, writes it, then answers the
/// requests waiting to hear of a change. Reads come here too, since the first
/// one after a Curfew or a Morning boundary settles it.
fn save(ledger: &Ledger, path: &Path) {
    let state = ledger.save();
    let mut saved = SAVED.lock().unwrap();
    if *saved == state {
        return;
    }
    replace(path, &state).expect("write state.json");
    *saved = state;
    drop(saved);
    HELD.changed(|| ledger.revision());
}

/// Writes to a temporary file, then renames it into place, so a crash
/// mid-write can never leave a half-written file.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

/// Every app's minutes, in a file of their own beside state.json, read when
/// they're asked for. A problem with it is only ever that request's: blocking
/// never waits on it, and a file that can't be read is left as it is.
fn load_apps(config: &Config) -> Result<AppTime, (u16, String)> {
    let read = match fs::read_to_string(config.data_dir.join(APPS_FILE)) {
        Ok(saved) => serde_json::from_str(&saved).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AppTime::default()),
        Err(e) => Err(e.to_string()),
    };
    read.map_err(apps_failed)
}

const APPS_FILE: &str = "apps.json";

fn keep_apps(
    config: &Config,
    report: AppReport,
    today: jiff::civil::Date,
    zone: &jiff::tz::TimeZone,
) -> (u16, String) {
    let mut time = match load_apps(config) {
        Ok(time) => time,
        Err(failed) => return failed,
    };
    if !time.report(report, today, zone) {
        return (
            400,
            json(&Message {
                message: "only Days the log covers, 24 hours of at most 60 minutes, and a name for each app",
            }),
        );
    }
    match replace(&config.data_dir.join(APPS_FILE), &json(&time)) {
        Ok(()) => (200, json(&Message { message: "kept" })),
        Err(e) => apps_failed(e.to_string()),
    }
}

fn apps_failed(problem: String) -> (u16, String) {
    eprintln!("{APPS_FILE}: {problem}");
    (
        500,
        json(&Message {
            message: "the Ledger can't use its apps.json",
        }),
    )
}

/// A file's bytes, or None only when it doesn't exist. Any other failure
/// stops the Ledger: starting over in its place would save an empty Bank
/// over the real one, or a new signing key or no access code.
fn read_if_there(path: &Path) -> Option<Vec<u8>> {
    match fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => panic!("can't read {}: {error}", path.display()),
    }
}

fn text(bytes: Vec<u8>, path: &Path) -> String {
    String::from_utf8(bytes).unwrap_or_else(|_| panic!("{} is not text", path.display()))
}

/// Loads the signing key, or creates one on first run. The public half is
/// written next to it for copying onto Enforcers.
fn load_or_create_key(data_dir: &Path) -> SigningKey {
    let key_path = data_dir.join("signing.key");
    if let Some(bytes) = read_if_there(&key_path) {
        let bytes: [u8; 32] = bytes.try_into().expect("signing.key is 32 bytes");
        return SigningKey::from_bytes(&bytes);
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the OS random number generator works");
    fs::write(&key_path, bytes).expect("write signing.key");
    restrict_to_owner(&key_path);
    let key = SigningKey::from_bytes(&bytes);
    let public = URL_SAFE_NO_PAD.encode(key.verifying_key().to_bytes());
    fs::write(data_dir.join("public.key"), public + "\n").expect("write public.key");
    eprintln!("created a new signing key in {}", key_path.display());
    key
}

#[cfg(unix)]
fn restrict_to_owner(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .expect("restrict a secret file to its owner");
}

#[cfg(not(unix))]
fn restrict_to_owner(_path: &Path) {}

/// How often to check each task manager while someone is looking, so a task
/// done there shows here soon after. A check usually takes two requests
/// (time blocks, then completions), and more for each extra page or newly
/// done Todoist task; then the next waits longer (see `TODOIST_SPACING`).
const WATCHED_POLL: Duration = Duration::from_secs(5);

/// The least time a check waits per request it made, to keep each service
/// under about 40% of its rate limit, with the rest left for other tools on
/// the same account. Todoist allows 1,000 requests in 15 minutes, for the
/// user across every app, so 400 there; ClickUp allows 100 a minute for
/// the token, so 40.
const TODOIST_SPACING: Duration = Duration::from_millis(2250);
const CLICKUP_SPACING: Duration = Duration::from_millis(1500);

/// One task manager's check (see `poll_todoist`).
type Check = fn(&Config, &TimeZone, Timestamp, &Mutex<Ledger>) -> Polled;

thread_local! {
    /// Requests this thread has sent to a task manager: each service checks
    /// on a thread of its own, so this counts that service's alone.
    static REQUESTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

trait CallCounted {
    /// `call`, counted in `REQUESTS`.
    fn call_counted(self) -> Result<ureq::http::Response<ureq::Body>, ureq::Error>;
}

impl CallCounted for ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    fn call_counted(self) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        REQUESTS.with(|n| n.set(n.get() + 1));
        self.call()
    }
}

/// How long after a check started the next may start while someone is
/// looking, for one that made `requests` requests.
fn watched_every(spacing: Duration, requests: u32) -> Duration {
    WATCHED_POLL.max(spacing * requests)
}

/// Starts checking each task manager on a thread of its own, so a slow or
/// failing one never holds up the other.
fn poll_services(config: &Arc<Config>, ledger: &Arc<Mutex<Ledger>>, state_path: &Path) {
    for (source, check, spacing) in [
        ("todoist", poll_todoist as Check, TODOIST_SPACING),
        ("clickup", poll_clickup as Check, CLICKUP_SPACING),
    ] {
        let (config, ledger, state_path) = (
            Arc::clone(config),
            Arc::clone(ledger),
            state_path.to_path_buf(),
        );
        thread::spawn(move || poll_forever(source, check, spacing, &config, &ledger, &state_path));
    }
}

fn poll_forever(
    source: &str,
    check: Check,
    spacing: Duration,
    config: &Config,
    ledger: &Mutex<Ledger>,
    state_path: &Path,
) {
    let wait = Duration::from_secs(config.poll_minutes * 60);
    loop {
        let started = Instant::now();
        REQUESTS.with(|n| n.set(0));
        let now = Timestamp::now();
        let zone = ledger.lock().unwrap().settings(now).time_zone.clone();
        let trouble = match check(config, &zone, now, ledger) {
            Ok(found) => {
                note_poll(source, &Ok(()));
                take(source, found, ledger, state_path);
                false
            }
            Err(error) => {
                // Said once, not at every check until it's put right.
                if note_poll(source, &Err(describe_poll_error(error.as_ref()))) {
                    eprintln!("{source}: {error}");
                }
                !error.is::<NotConnected>()
            }
        };
        let every = watched_every(spacing, REQUESTS.with(|n| n.get()));
        wait_for_next_check(&HELD, started, wait, every, trouble);
    }
}

/// Records what one check found.
fn take(source: &str, found: Found, ledger: &Mutex<Ledger>, state_path: &Path) {
    let mut ledger = ledger.lock().unwrap();
    // The check took a while, and the Day may have turned meanwhile.
    let now = Timestamp::now();
    // Undone ones first, so a task done again since can count again, in the
    // same step as far as anyone reading the Ledger can tell.
    ledger.undo(&found.undone, now);
    // Completions next, so a block whose task was just done is marked
    // done before its task drops out of the planned ones.
    if !found.completions.is_empty() {
        let credited = ledger.record(&found.completions, now);
        if credited.kept + credited.forfeited > 0 {
            eprintln!(
                "credited {} Vouchers, forfeited {}",
                credited.kept, credited.forfeited
            );
        }
    }
    if let Some((seen, covers)) = found.blocks {
        ledger.plan(source, &seen, covers, now);
    }
    // Each check sees three days of completions again, so most change
    // nothing, and those aren't written.
    save(&ledger, state_path);
}

/// Waits until the next check is due: `watched_every` after this one started
/// while someone is looking, at once if someone starts looking after that,
/// and otherwise once `wait` is up. A service having trouble is left alone
/// for the whole `wait`.
fn wait_for_next_check(
    held: &held::Held,
    started: Instant,
    wait: Duration,
    watched_every: Duration,
    trouble: bool,
) {
    loop {
        let left = wait.saturating_sub(started.elapsed());
        if left.is_zero() {
            return;
        }
        if trouble {
            thread::sleep(left);
            return;
        }
        if held.watched() {
            thread::sleep(watched_every.saturating_sub(started.elapsed()).min(left));
            return;
        }
        held.until_watched(left);
    }
}

/// How far back each check looks. Matches the Ledger's two-day earning window.
const LOOK_BACK: Duration = Duration::from_secs(3 * 24 * 60 * 60);

/// What one check of a task manager found.
struct Found {
    completions: Vec<voucher_ledger::Completion>,
    /// Completions since undone, to take back if they counted.
    undone: Vec<voucher_ledger::Undone>,
    /// Its time blocks, and the span they are all of the blocks for (see
    /// `Ledger::plan`). None when reading them failed this time.
    blocks: Option<Blocks>,
}

/// A service's time blocks, and the span they are all of its blocks for.
type Blocks = (Vec<Scheduled>, (Timestamp, Timestamp));

type Polled = Result<Found, Box<dyn std::error::Error>>;

/// A source with no token saved yet.
#[derive(Debug)]
struct NotConnected;

impl std::fmt::Display for NotConnected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no token saved")
    }
}

impl std::error::Error for NotConnected {}

fn read_token(file: &Path) -> Result<String, Box<dyn std::error::Error>> {
    match fs::read_to_string(file) {
        Ok(token) if !token.trim().is_empty() => Ok(token.trim().to_string()),
        _ => Err(Box::new(NotConnected)),
    }
}

fn clickup_get(token: &str, path: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let body = AGENT
        .get(format!("https://api.clickup.com/api/v2/{path}"))
        .header("Authorization", token)
        .call_counted()?
        .body_mut()
        .read_to_string()?;
    Ok(serde_json::from_str(&body)?)
}

/// Asks the Ledger which completions still need their planned minutes looked
/// up (see `Ledger::would_earn`); the rest keep 0, which `record` passes over
/// anyway. A task undone and ticked off again since is looked up as new.
fn poll_todoist(
    config: &Config,
    zone: &TimeZone,
    now: Timestamp,
    ledger: &Mutex<Ledger>,
) -> Polled {
    let token = read_token(&config.todoist_token_file)?;
    let since = now.checked_sub(LOOK_BACK)?.to_string();
    let excluded: Vec<&str> = config
        .todoist_excluded_projects
        .iter()
        .map(String::as_str)
        .collect();
    // Time blocks before completions: a recurring task done between the two
    // requests then shows its finished block first, and its next one only
    // on the next check, after the completion has marked the first done.
    let blocks = match todoist_blocks(&token, &excluded, zone, now) {
        Ok(found) => Some(found),
        Err(error) => {
            eprintln!("todoist time blocks: {error}");
            None
        }
    };
    let mut events = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut request = AGENT
            .get("https://api.todoist.com/api/v1/activities")
            .header("Authorization", format!("Bearer {token}"))
            // A JSON list, as Todoist's own SDK sends it.
            .query("object_event_types", r#"["item:completed","item:uncompleted"]"#)
            .query("date_from", &since)
            .query("limit", "100");
        if let Some(cursor) = &cursor {
            request = request.query("cursor", cursor);
        }
        let page = request.call_counted()?.body_mut().read_to_string()?;
        events.extend(todoist::events(&page)?);
        cursor = serde_json::from_str::<serde_json::Value>(&page)?["next_cursor"]
            .as_str()
            .map(String::from);
        if cursor.is_none() {
            break;
        }
    }
    let (completions, undone) = todoist::completions(events, &excluded);
    let completions = completions
        .into_iter()
        .filter_map(|mut completion| {
            if !ledger.lock().unwrap().would_earn(&completion.task, completion.at, &undone, now) {
                return Some(completion);
            }
            let id = completion.task.trim_start_matches("todoist:");
            match todoist_minutes(&token, id) {
                Ok(minutes) => {
                    completion.minutes = minutes;
                    Some(completion)
                }
                // Left out this time, so it counts on a later check rather
                // than counting now with nothing planned.
                Err(error) => {
                    eprintln!("todoist planned minutes of {id}: {error}");
                    None
                }
            }
        })
        .collect();
    Ok(Found {
        completions,
        undone,
        blocks,
    })
}

/// The minutes one Todoist task was planned for (see `todoist::minutes`). A
/// task deleted since it was done counts 0.
fn todoist_minutes(token: &str, id: &str) -> Result<u32, Box<dyn std::error::Error>> {
    let response = AGENT
        .get(format!("https://api.todoist.com/api/v1/tasks/{id}"))
        .header("Authorization", format!("Bearer {token}"))
        .call_counted();
    match response {
        Ok(mut response) => Ok(todoist::minutes(&response.body_mut().read_to_string()?)?),
        Err(ureq::Error::StatusCode(404)) => Ok(0),
        Err(error) => Err(error.into()),
    }
}

/// Local midnight today to midnight after tomorrow.
fn today_and_tomorrow(
    zone: &TimeZone,
    now: Timestamp,
) -> Result<(Timestamp, Timestamp), jiff::Error> {
    let midnight = now.to_zoned(zone.clone()).start_of_day()?;
    Ok((
        midnight.timestamp(),
        midnight.checked_add(jiff::Span::new().days(2))?.timestamp(),
    ))
}

/// Todoist's time blocks today and tomorrow (its own "today | tomorrow"
/// filter, by calendar date), and the span that covers.
fn todoist_blocks(
    token: &str,
    excluded: &[&str],
    zone: &TimeZone,
    now: Timestamp,
) -> Result<Blocks, Box<dyn std::error::Error>> {
    let covers = today_and_tomorrow(zone, now)?;
    let mut blocks = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut request = AGENT
            .get("https://api.todoist.com/api/v1/tasks/filter")
            .header("Authorization", format!("Bearer {token}"))
            .query("query", "today | tomorrow")
            .query("limit", "200");
        if let Some(cursor) = &cursor {
            request = request.query("cursor", cursor);
        }
        let page = request.call_counted()?.body_mut().read_to_string()?;
        blocks.extend(todoist::scheduled(&page, excluded, zone)?);
        cursor = serde_json::from_str::<serde_json::Value>(&page)?["next_cursor"]
            .as_str()
            .map(String::from);
        if cursor.is_none() {
            return Ok((blocks, covers));
        }
    }
}

/// The ClickUp user and Workspace last found from a token, kept so each check
/// doesn't look them up again: (token, user, Workspace).
static CLICKUP_IDS: Mutex<Option<(String, u64, String)>> = Mutex::new(None);

/// The configured ClickUp user and Workspace, or else the token's own user
/// and first Workspace.
fn clickup_ids(config: &Config, token: &str) -> Result<(u64, String), Box<dyn std::error::Error>> {
    if let (Some(user), Some(team)) = (config.clickup_user_id, &config.clickup_team_id) {
        return Ok((user, team.clone()));
    }
    if let Some((known, user, team)) = &*CLICKUP_IDS.lock().unwrap()
        && known == token
    {
        return Ok((*user, team.clone()));
    }
    let user_id = match config.clickup_user_id {
        Some(id) => id,
        None => clickup_get(token, "user")?["user"]["id"]
            .as_u64()
            .ok_or("no user id")?,
    };
    let team_id = match &config.clickup_team_id {
        Some(id) => id.clone(),
        None => clickup_get(token, "team")?["teams"][0]["id"]
            .as_str()
            .ok_or("no workspace")?
            .to_string(),
    };
    *CLICKUP_IDS.lock().unwrap() = Some((token.to_string(), user_id, team_id.clone()));
    Ok((user_id, team_id))
}

/// Like `poll_todoist`, though ClickUp's completions carry their own minutes.
fn poll_clickup(
    config: &Config,
    zone: &TimeZone,
    now: Timestamp,
    _ledger: &Mutex<Ledger>,
) -> Polled {
    let token = read_token(&config.clickup_token_file)?;
    let (user_id, team_id) = clickup_ids(config, &token)?;
    // Looked up again next time, in case the token lost that Workspace.
    let forget_ids = || *CLICKUP_IDS.lock().unwrap() = None;
    let since_ms = now.checked_sub(LOOK_BACK)?.as_millisecond().to_string();
    // Time blocks before completions, as for Todoist.
    let blocks = match clickup_blocks(&token, &team_id, user_id, zone, now) {
        Ok(found) => Some(found),
        Err(error) => {
            forget_ids();
            eprintln!("clickup time blocks: {error}");
            None
        }
    };
    let mut completions = Vec::new();
    let done = [("include_closed", "true"), ("date_done_gt", &since_ms)];
    let pages = clickup_tasks(&token, &team_id, user_id, &done).inspect_err(|_| forget_ids())?;
    for page in pages {
        completions.extend(clickup::completions(&page, user_id)?);
    }
    Ok(Found {
        completions,
        // ClickUp doesn't say when a task is reopened.
        undone: Vec::new(),
        blocks,
    })
}

/// ClickUp's time blocks today and tomorrow, and the span that covers.
fn clickup_blocks(
    token: &str,
    team_id: &str,
    user_id: u64,
    zone: &TimeZone,
    now: Timestamp,
) -> Result<Blocks, Box<dyn std::error::Error>> {
    let covers = today_and_tomorrow(zone, now)?;
    // By due date, so one starting late tomorrow can be due the Day after.
    let last = covers.1.checked_add(jiff::SignedDuration::from_hours(
        clickup::LONGEST_BLOCK_HOURS,
    ))?;
    let (from, to) = (
        covers.0.as_millisecond().to_string(),
        (last.as_millisecond() + 1).to_string(),
    );
    let mut blocks = Vec::new();
    let due = [("due_date_gt", from.as_str()), ("due_date_lt", &to)];
    for page in clickup_tasks(token, team_id, user_id, &due)? {
        blocks.extend(clickup::scheduled(&page, user_id, zone)?);
    }
    Ok((blocks, covers))
}

/// Every page of the user's ClickUp tasks that `filters` let through.
fn clickup_tasks(
    token: &str,
    team_id: &str,
    user_id: u64,
    filters: &[(&str, &str)],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut pages = Vec::new();
    for page in 0.. {
        let mut request = AGENT
            .get(format!(
                "https://api.clickup.com/api/v2/team/{team_id}/task"
            ))
            .header("Authorization", token)
            .query("subtasks", "true")
            .query("assignees[]", user_id.to_string())
            .query("page", page.to_string());
        for (key, value) in filters {
            request = request.query(*key, *value);
        }
        let body = request.call_counted()?.body_mut().read_to_string()?;
        // ClickUp returns up to 100 tasks per page; a shorter page is the last.
        let on_page = serde_json::from_str::<serde_json::Value>(&body)?["tasks"]
            .as_array()
            .map_or(0, Vec::len);
        pages.push(body);
        if on_page < 100 {
            break;
        }
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(200);

    fn time_waited(held: &held::Held, wait: Duration, trouble: bool) -> Duration {
        let started = Instant::now();
        wait_for_next_check(held, started, wait, SHORT, trouble);
        started.elapsed()
    }

    #[test]
    fn unwatched_checks_wait_the_whole_wait() {
        let waited = time_waited(&held::Held::new(), Duration::from_millis(600), false);
        assert!(waited >= Duration::from_millis(600), "{waited:?}");
    }

    #[test]
    fn watched_checks_come_quickly() {
        let held = held::Held::new();
        held.watch_now();
        let waited = time_waited(&held, Duration::from_secs(30), false);
        assert!(
            waited >= SHORT && waited < Duration::from_secs(5),
            "{waited:?}"
        );
    }

    #[test]
    fn someone_starting_to_watch_brings_the_next_check() {
        let held = std::sync::Arc::new(held::Held::new());
        // Started before the watcher, so it can't have waited less than it slept.
        let started = Instant::now();
        let watcher = {
            let held = std::sync::Arc::clone(&held);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(400));
                held.watch_now();
            })
        };
        wait_for_next_check(&held, started, Duration::from_secs(30), SHORT, false);
        let waited = started.elapsed();
        watcher.join().unwrap();
        assert!(
            waited >= Duration::from_millis(400) && waited < Duration::from_secs(5),
            "{waited:?}"
        );
    }

    #[test]
    fn checks_that_take_more_requests_space_out() {
        assert_eq!(watched_every(TODOIST_SPACING, 2), WATCHED_POLL);
        assert_eq!(watched_every(CLICKUP_SPACING, 2), WATCHED_POLL);
        assert_eq!(
            watched_every(TODOIST_SPACING, 6),
            Duration::from_millis(13_500)
        );
        // At most 400 Todoist requests in 15 minutes, and 40 ClickUp ones in one,
        // however many each check takes.
        for requests in 1..50u128 {
            let n = u32::try_from(requests).unwrap();
            let todoist = watched_every(TODOIST_SPACING, n).as_millis();
            let clickup = watched_every(CLICKUP_SPACING, n).as_millis();
            assert!(requests * 900_000 <= 400 * todoist, "{requests}");
            assert!(requests * 60_000 <= 40 * clickup, "{requests}");
        }
    }

    #[test]
    fn a_service_in_trouble_waits_the_whole_wait_even_watched() {
        let held = held::Held::new();
        held.watch_now();
        let waited = time_waited(&held, Duration::from_millis(800), true);
        assert!(waited >= Duration::from_millis(800), "{waited:?}");
    }

    #[test]
    fn a_silent_service_times_out() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (done, wait) = std::sync::mpsc::channel::<()>();
        let server = thread::spawn(move || {
            let (_client, _) = listener.accept().unwrap();
            // Close the connection even if the timeout regresses.
            let _ = wait.recv_timeout(Duration::from_secs(5));
        });
        let result = agent(Duration::from_millis(200))
            .get(url)
            .config()
            .proxy(None)
            .build()
            .call();
        drop(done);
        assert!(matches!(result, Err(ureq::Error::Timeout(_))), "{result:?}");
        server.join().unwrap();
    }
}
