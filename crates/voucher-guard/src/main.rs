//! voucher-guard: Voucher's Windows Enforcer, a service running as SYSTEM.
//!
//! Every few seconds it reads the Ledger's status (keeping the last answer
//! for when the network is gone), decides whether Distractions are allowed,
//! closes blocked programs, and writes or clears browser policy. Once a
//! minute it checks in, so a stopped guard shows in the Log as a Gap.
//!
//! The Voucher app talks to it on 127.0.0.1:8790: `GET /state` (to show the
//! blocked-program window and any update), `POST /pass` (a pass now, after a
//! tear, rather than up to five seconds later), and on Windows `POST /update`
//! (installs the newer release) and `POST /check` (looks for one now; see
//! `updates`).
//!
//! Usage: `voucher-guard run` in a console; `connect <url> <key> [code]` to
//! point it at a Ledger, which on Windows only an administrator can do (the
//! app asks for one); `install` and `uninstall` (with `--purge` to remove
//! everything Voucher kept on the PC) as an administrator on Windows; Windows
//! starts it as `voucher-guard service`.

#[cfg(windows)]
mod group_policy;
#[cfg(windows)]
mod updates;
#[cfg(windows)]
mod windows;

use std::{
    env, fs,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::VerifyingKey;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tiny_http::{Header, Method, Response, Server};
use voucher_guard::{Decision, decide, is_distraction, label_for};

#[derive(Serialize, Deserialize, Clone)]
struct Connection {
    url: String,
    key: String,
    /// The Ledger's access code, if it has one.
    #[serde(default)]
    code: Option<String>,
}

impl Connection {
    fn get(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        let request = AGENT.get(format!("{}{path}", self.url));
        match &self.code {
            Some(code) => request.header("Authorization", &format!("Bearer {code}")),
            None => request,
        }
    }

    fn post(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithBody> {
        let request = AGENT.post(format!("{}{path}", self.url));
        match &self.code {
            Some(code) => request.header("Authorization", &format!("Bearer {code}")),
            None => request,
        }
    }
}

/// The last program closed, for the app's "Steam is paused" window.
#[derive(Serialize, Clone)]
struct Closed {
    label: String,
    path: String,
    at: i64,
}

#[derive(Serialize, Default)]
struct State {
    connected: bool,
    device: String,
    decision: Option<Decision>,
    last_closed: Option<Closed>,
    /// When the guard last heard from the Ledger, Unix seconds.
    ledger_seen: Option<i64>,
    /// The public key of the Ledger it's pointed at, so the app can tell
    /// whether that's its own Ledger. Public, like the key itself.
    ledger_key: Option<String>,
    /// The Ledger's current Day, and how many times each program was closed in it.
    day: String,
    closes: std::collections::BTreeMap<String, u32>,
    /// A newer release's version, once the guard has found one.
    update: Option<String>,
    /// The browsers whose policy the last pass couldn't change, so they block
    /// what they did before it.
    unwritten: Vec<&'static str>,
}

/// The guard's own folder: `data` beside it, inside Voucher's install
/// folder on Windows, so everything machine-wide is in one place.
/// Elsewhere, `VOUCHER_GUARD_DIR` or `guard-data`, for trying it out. Windows
/// ignores the variable: any account can set one, and `connect` runs as an
/// administrator.
fn data_dir() -> PathBuf {
    if cfg!(windows) {
        return env::current_exe().expect("own path").with_file_name("data");
    }
    env::var("VOUCHER_GUARD_DIR").map_or_else(|_| "guard-data".into(), PathBuf::from)
}

fn device_name() -> String {
    env::var("COMPUTERNAME")
        .or_else(|_| env::var("HOSTNAME"))
        .unwrap_or_else(|_| "windows".into())
}

fn load_connection() -> Option<Connection> {
    serde_json::from_str(&fs::read_to_string(data_dir().join("connection.json")).ok()?).ok()
}

fn verifying_key(c: &Connection) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = URL_SAFE_NO_PAD.decode(&c.key).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// One for every pass, so each reuses the last one's connection to the Ledger.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(4)))
        .build()
        .into()
});

/// The Ledger's last answer, also kept in a file for when the guard starts
/// without a network. Read and written only when the answer changes.
struct LastStatus {
    file: PathBuf,
    text: String,
    status: Option<serde_json::Value>,
    saved: bool,
}

impl LastStatus {
    fn load(file: PathBuf) -> Self {
        let text = fs::read_to_string(&file).unwrap_or_default();
        let status = serde_json::from_str(&text).ok();
        Self { file, text, status, saved: true }
    }

    /// Takes the Ledger's answer; says whether it could be read.
    fn take(&mut self, text: String) -> bool {
        if text != self.text {
            let Ok(status) = serde_json::from_str(&text) else {
                return false;
            };
            self.status = Some(status);
            self.text = text;
            self.saved = false;
        }
        if !self.saved {
            self.saved = fs::write(&self.file, &self.text).is_ok();
        }
        self.status.is_some()
    }
}

/// What ends the loop's wait between passes early.
enum Wake {
    Stop,
    /// The app asked for a pass now: something was just torn.
    Pass,
}

/// Passes come this often, and never closer together than `SOONEST`, however
/// often the app asks: each one reads the Ledger.
const EVERY: Duration = Duration::from_secs(5);
const SOONEST: Duration = Duration::from_secs(1);

/// Waits for the next pass, which `began` the last one: five seconds after
/// it, or a second after it once the app asks for a pass. False once asked
/// to stop.
fn wait_for_next(wake: &mpsc::Receiver<Wake>, began: Instant) -> bool {
    let mut until = began + EVERY;
    loop {
        match wake.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Err(RecvTimeoutError::Timeout) => return true,
            Ok(Wake::Pass) => until = until.min(began + SOONEST),
            Ok(Wake::Stop) | Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}

/// The loop: a pass every five seconds, or sooner when the app asks, a
/// check-in every minute, until something arrives on `stop`.
pub fn run(stop: mpsc::Receiver<()>) {
    fs::create_dir_all(data_dir()).ok();
    #[cfg(windows)]
    windows::protect_data_dir(&data_dir());
    let state = Arc::new(Mutex::new(State {
        device: device_name(),
        ..State::default()
    }));
    // One waiting place for both: room for one ask, since asks made while
    // one is waiting add nothing, and a stop always gets through.
    let (wake, woken) = mpsc::sync_channel(1);
    let stopping = wake.clone();
    thread::spawn(move || {
        let _ = stop.recv();
        let _ = stopping.send(Wake::Stop);
    });
    let api_state = Arc::clone(&state);
    thread::spawn(move || serve(api_state, wake));
    #[cfg(windows)]
    updates::start(Arc::clone(&state));

    let mut system = System::new();
    // Not some minutes before now: Windows counts an Instant from about when
    // the PC started, and going back past that panics, so a guard started with
    // the PC would crash until it had been on that long.
    let mut last_check_in: Option<Instant> = None;
    let mut last = LastStatus::load(data_dir().join("status.json"));
    loop {
        let began = Instant::now();
        let connection = load_connection();
        let now = Timestamp::now();
        let mut fresh = false;
        if let Some(c) = &connection {
            fresh = c
                .get("/status")
                .call()
                .ok()
                .and_then(|mut r| r.body_mut().read_to_string().ok())
                .is_some_and(|text| last.take(text));
            if fresh && last_check_in.is_none_or(|at| at.elapsed() > Duration::from_secs(60)) {
                let device = device_name();
                let _ = c.post(&format!("/check-in?device={device}")).send_empty();
                last_check_in = Some(Instant::now());
            }
        }
        let status = last.status.as_ref();
        let decision = match (&connection, status) {
            (Some(c), Some(status)) => {
                verifying_key(c).map(|key| decide(status, &key, &device_name(), now))
            }
            _ => None,
        };
        if let Some(d) = &decision {
            if !d.allowed
                && let Some(closed) = close_distractions(&mut system, d)
            {
                let mut s = state.lock().unwrap();
                *s.closes.entry(closed.label.clone()).or_insert(0) += 1;
                s.last_closed = Some(closed);
            }
            #[cfg(windows)]
            {
                let unwritten = windows::write_policies(&voucher_guard::policies(d));
                state.lock().unwrap().unwritten = unwritten;
            }
        }
        {
            let mut s = state.lock().unwrap();
            // A new Day starts the counts again.
            let day = status
                .and_then(|st| st["today"]["day"].as_str())
                .unwrap_or_default()
                .to_string();
            if !day.is_empty() && day != s.day {
                s.day = day;
                s.closes.clear();
            }
            s.connected = connection.is_some();
            s.ledger_key = connection.as_ref().map(|c| c.key.clone());
            s.decision = decision;
            if fresh {
                s.ledger_seen = Some(now.as_second());
            }
        }
        // A stop request ends the wait at once.
        if !wait_for_next(&woken, began) {
            return;
        }
    }
}

/// Closes every running Distraction; returns the last one closed.
fn close_distractions(system: &mut System, d: &Decision) -> Option<Closed> {
    if d.programs.is_empty() && !d.games {
        return None;
    }
    // Only where each program is. Asking for everything costs several calls
    // per process for its memory, CPU, and disk use.
    let wanted = ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, wanted);
    let mut closed = None;
    for process in system.processes().values() {
        let Some(path) = process.exe().and_then(|p| p.to_str()) else {
            continue;
        };
        if is_distraction(path, d) && process.kill() {
            closed = Some(Closed {
                label: label_for(path, d),
                path: path.to_string(),
                at: Timestamp::now().as_second(),
            });
        }
    }
    closed
}

/// The app's window onto the guard, on the loopback interface only.
fn serve(state: Arc<Mutex<State>>, wake: mpsc::SyncSender<Wake>) {
    let Ok(server) = Server::http("127.0.0.1:8790") else {
        eprintln!("voucher-guard: port 8790 is taken");
        return;
    };
    for request in server.incoming_requests() {
        // Downloading takes a while, so it answers on its own thread.
        #[cfg(windows)]
        if (request.method(), request.url()) == (&Method::Post, "/update") {
            thread::spawn(move || updates::install(request));
            continue;
        }
        #[cfg(windows)]
        if (request.method(), request.url()) == (&Method::Post, "/check") {
            let state = Arc::clone(&state);
            thread::spawn(move || updates::check_now(request, state));
            continue;
        }
        let (code, body) = match (request.method(), request.url()) {
            (Method::Get, "/state") => {
                (200, serde_json::to_string(&*state.lock().unwrap()).unwrap())
            }
            // Full means a pass is already asked for. Safe from anyone: the
            // pass still only believes what the Ledger signed.
            (Method::Post, "/pass") => {
                let _ = wake.try_send(Wake::Pass);
                (200, "true".into())
            }
            _ => (404, "\"unknown\"".into()),
        };
        respond(request, code, body);
    }
}

fn respond(request: tiny_http::Request, code: u16, body: String) {
    let header = Header::from_bytes("Content-Type", "application/json").unwrap();
    let _ = request.respond(
        Response::from_string(body)
            .with_status_code(code)
            .with_header(header),
    );
}

/// `voucher-guard connect <url> <key> [code]`: points the guard at a Ledger,
/// replacing any earlier one. On Windows the guard's folder is open only to
/// SYSTEM and administrators, so only an administrator can do this: a
/// standard account can't point the guard at a Ledger of its own. The app
/// runs it through Windows' administrator prompt.
fn connect(args: &[String]) -> Result<(), String> {
    let (url, key, code) = match args {
        [url, key] => (url, key, None),
        [url, key, code] => (url, key, Some(code)),
        _ => return Err("usage: voucher-guard connect <url> <key> [code]".into()),
    };
    let connection = Connection {
        url: url.trim().trim_end_matches('/').to_string(),
        key: key.trim().to_string(),
        code: code.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()),
    };
    if !(connection.url.starts_with("http://") || connection.url.starts_with("https://")) {
        return Err(format!("{} isn't a Ledger address", connection.url));
    }
    if verifying_key(&connection).is_none() {
        return Err("that isn't a Ledger's public key".into());
    }
    let denied = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "only an administrator can connect the guard".to_string(),
        _ => e.to_string(),
    };
    let file = data_dir().join("connection.json");
    let text = serde_json::to_string(&connection).unwrap();
    fs::write(&file, &text)
        .or_else(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                fs::create_dir_all(data_dir())?;
                #[cfg(windows)]
                windows::protect_data_dir(&data_dir());
                fs::write(&file, &text)
            }
            _ => Err(e),
        })
        .map_err(denied)
}

fn main() {
    let command = env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "run" => {
            // Nothing stops it but closing the console.
            let (_stop, stopped) = mpsc::channel();
            run(stopped);
        }
        "connect" => {
            if let Err(e) = connect(&env::args().skip(2).collect::<Vec<_>>()) {
                eprintln!("voucher-guard: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(windows)]
        "service" => windows::service_main(),
        #[cfg(windows)]
        "install" => {
            if let Err(e) = windows::install() {
                eprintln!("voucher-guard: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(windows)]
        "uninstall" => windows::uninstall(env::args().any(|a| a == "--purge")),
        _ => eprintln!("usage: voucher-guard run | connect <url> <key> [code] | install | uninstall [--purge]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_brings_the_next_pass_to_a_second_after_the_last() {
        let (wake, woken) = mpsc::sync_channel(1);
        let began = Instant::now();
        wake.send(Wake::Pass).unwrap();
        assert!(wait_for_next(&woken, began));
        let waited = began.elapsed();
        assert!(waited >= SOONEST && waited < Duration::from_secs(2), "{waited:?}");
    }

    #[test]
    fn an_ask_long_after_the_last_pass_starts_one_at_once() {
        let (wake, woken) = mpsc::sync_channel(1);
        let began = Instant::now() - Duration::from_secs(3);
        let asked = Instant::now();
        wake.send(Wake::Pass).unwrap();
        assert!(wait_for_next(&woken, began));
        assert!(asked.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn a_stop_ends_the_wait_at_once() {
        let (wake, woken) = mpsc::sync_channel(1);
        let began = Instant::now();
        wake.send(Wake::Stop).unwrap();
        assert!(!wait_for_next(&woken, began));
        assert!(began.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn without_an_ask_the_pass_waits_five_seconds() {
        let (_wake, woken) = mpsc::sync_channel::<Wake>(1);
        let began = Instant::now() - Duration::from_millis(4800);
        assert!(wait_for_next(&woken, began));
        assert!(began.elapsed() >= EVERY);
    }
}
