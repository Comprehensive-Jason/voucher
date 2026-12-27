use ed25519_dalek::SigningKey;
use jiff::{Timestamp, civil::time, tz::TimeZone};
use std::collections::BTreeMap;

use voucher_ledger::{
    Change, Completion, Effect, Ledger, Settings, Source, SourceKind, default_sources,
};

fn settings() -> Settings {
    Settings {
        time_zone: TimeZone::get("America/Los_Angeles").unwrap(),
        bank_limit: 24,
        unlock_minutes: 10,
        curfew_start: time(22, 0, 0, 0),
        curfew_end: time(6, 0, 0, 0),
        morning_boundary: time(6, 0, 0, 0),
        daily_goal: 16,
        earn_in_curfew: true,
        sources: default_sources(),
        blocklists: voucher_ledger::default_blocklists(),
        released_devices: Default::default(),
    }
}

fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

fn fresh() -> Ledger {
    Ledger::new(
        settings(),
        SigningKey::from_bytes(&[7; 32]),
        at("2026-10-01T00:00-07:00"),
    )
}

fn done(task: &str, moment: &str) -> Completion {
    Completion {
        task: task.into(),
        title: task.into(),
        at: at(moment),
        minutes: 30,
    }
}

fn planned(task: &str, moment: &str, minutes: u32) -> Completion {
    Completion {
        minutes,
        ..done(task, moment)
    }
}

fn change(ledger: &mut Ledger, source: &str, on: bool, every: u32, moment: &str) -> Effect {
    ledger.request(
        Change::Source {
            id: source.into(),
            on,
            every,
        },
        at(moment),
    )
}

#[test]
fn tasks_from_both_services_share_one_counter() {
    let mut ledger = fresh();
    change(&mut ledger, "tasks", true, 60, "2026-10-07T07:00-07:00");

    ledger.record(
        &[done("todoist:a", "2026-10-07T08:00-07:00")],
        at("2026-10-07T08:01-07:00"),
    );
    assert_eq!(ledger.bank(), 0);
    ledger.record(
        &[done("clickup:b", "2026-10-07T09:00-07:00")],
        at("2026-10-07T09:01-07:00"),
    );
    assert_eq!(ledger.bank(), 1);
}

#[test]
fn tasks_earn_by_planned_minutes_and_carry_the_rest_to_the_next() {
    let mut ledger = fresh();
    assert_eq!(
        ledger.settings(at("2026-10-07T07:00-07:00")).sources["tasks"].every,
        30
    );

    // 45 planned minutes: one Voucher, 15 carried over.
    ledger.record(
        &[planned("todoist:a", "2026-10-07T08:00-07:00", 45)],
        at("2026-10-07T08:01-07:00"),
    );
    assert_eq!(ledger.bank(), 1);
    // 15 more makes the next 30.
    ledger.record(
        &[planned("clickup:b", "2026-10-07T09:00-07:00", 15)],
        at("2026-10-07T09:01-07:00"),
    );
    assert_eq!(ledger.bank(), 2);
    // Nothing planned earns nothing, and done again the same Day it still
    // counts only once, whatever it says the second time.
    ledger.record(
        &[planned("todoist:c", "2026-10-07T10:00-07:00", 0)],
        at("2026-10-07T10:01-07:00"),
    );
    ledger.record(
        &[planned("todoist:c", "2026-10-07T10:00-07:00", 120)],
        at("2026-10-07T10:06-07:00"),
    );
    assert_eq!(ledger.bank(), 2);
    // A heavy task pays for all of its planned time.
    ledger.record(
        &[planned("todoist:d", "2026-10-07T12:00-07:00", 90)],
        at("2026-10-07T12:01-07:00"),
    );
    assert_eq!(ledger.bank(), 5);
}

#[test]
fn would_earn_picks_out_the_completions_still_worth_looking_up() {
    let mut ledger = fresh();
    let now = at("2026-10-07T12:00-07:00");
    let new = |l: &Ledger, task: &str, moment: &str| l.would_earn(task, at(moment), &[], now);

    assert!(new(&ledger, "todoist:a", "2026-10-07T08:00-07:00"));
    ledger.record(&[planned("todoist:a", "2026-10-07T08:00-07:00", 30)], now);
    assert!(!new(&ledger, "todoist:a", "2026-10-07T08:00-07:00"));
    // The same recurring task done again the next Day is new again.
    assert!(new(&ledger, "todoist:a", "2026-10-06T08:00-07:00"));
    // Older than the earning window, or before the Ledger started.
    assert!(!new(&ledger, "todoist:old", "2026-10-03T08:00-07:00"));
    assert!(!new(&ledger, "todoist:early", "2026-09-30T23:00-07:00"));
    // Not in a switched-on Tasks group.
    assert!(!new(&ledger, "other:x", "2026-10-07T08:00-07:00"));
    change(&mut ledger, "tasks", false, 30, "2026-10-07T11:00-07:00");
    assert!(!new(&ledger, "todoist:b", "2026-10-07T08:00-07:00"));
}

#[test]
fn a_ledger_saved_while_tasks_paid_per_task_converts_its_rate_to_minutes_once() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved.as_object_mut().unwrap().remove("task_minutes");
    saved["settings"]["sources"]["tasks"]["every"] = serde_json::json!(2);
    saved["settings"]["sources"]["obsidian"]["every"] = serde_json::json!(45);
    saved["pending"] = serde_json::json!([[{ "Source": { "id": "tasks", "on": true, "every": 1 } }, "2026-10-08T13:00:00Z"]]);
    saved["days"] = serde_json::json!({ "2026-10-07": { "earned": 3, "goal": 16, "progress": { "tasks": 1, "obsidian": 20 } } });

    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    let now = at("2026-10-07T10:00-07:00");

    // One per 2 tasks becomes one per 60 planned minutes; other sources keep theirs.
    assert_eq!(ledger.settings(now).sources["tasks"].every, 60);
    assert_eq!(ledger.settings(now).sources["obsidian"].every, 45);
    assert!(matches!(
        &ledger.pending(now)[0].0,
        Change::Source { id, every: 30, .. } if id == "tasks"
    ));
    // The task already counted today is worth 30 minutes toward the next.
    ledger.record(&[planned("todoist:a", "2026-10-07T09:00-07:00", 30)], now);
    assert_eq!(ledger.bank(), 1);

    // Saved again and reloaded, it isn't converted a second time.
    let mut again = Ledger::load(&ledger.save(), key()).unwrap();
    assert_eq!(again.settings(now).sources["tasks"].every, 60);
}

#[test]
fn a_switched_off_source_earns_nothing_and_never_back_pays() {
    let mut ledger = fresh();
    assert_eq!(
        change(&mut ledger, "tasks", false, 30, "2026-10-07T07:00-07:00"),
        Effect::Now
    );

    ledger.record(
        &[done("clickup:a", "2026-10-07T08:00-07:00")],
        at("2026-10-07T08:01-07:00"),
    );
    let effect = change(&mut ledger, "tasks", true, 30, "2026-10-07T09:00-07:00");
    ledger.record(
        &[done("clickup:a", "2026-10-07T08:00-07:00")],
        at("2026-10-08T06:30-07:00"),
    );

    assert!(matches!(effect, Effect::At(_)));
    assert_eq!(ledger.bank(), 0);
}

#[test]
fn a_faster_rate_waits_for_morning_and_a_slower_one_applies_now() {
    let mut ledger = fresh();

    assert_eq!(
        change(&mut ledger, "obsidian", true, 45, "2026-10-07T10:00-07:00"),
        Effect::Now
    );
    assert!(matches!(
        change(&mut ledger, "obsidian", true, 20, "2026-10-07T10:05-07:00"),
        Effect::At(_)
    ));
    assert_eq!(
        ledger.settings(at("2026-10-07T11:00-07:00")).sources["obsidian"].every,
        45
    );
    assert_eq!(
        ledger.settings(at("2026-10-08T06:00-07:00")).sources["obsidian"].every,
        20
    );
}

#[test]
fn focused_minutes_earn_one_voucher_per_thirty_and_resending_a_total_pays_nothing() {
    let mut ledger = fresh();
    let day = "2026-10-07".parse().unwrap();

    ledger.report("obsidian", day, 25, None, at("2026-10-07T10:00-07:00"));
    assert_eq!(ledger.bank(), 0);
    ledger.report("obsidian", day, 64, None, at("2026-10-07T11:00-07:00"));
    ledger.report("obsidian", day, 64, None, at("2026-10-07T11:05-07:00"));
    assert_eq!(ledger.bank(), 2);

    let today = ledger.today(at("2026-10-07T11:10-07:00"));
    let obsidian = today.sources.iter().find(|s| s.id == "obsidian").unwrap();
    assert_eq!(
        (obsidian.earned, obsidian.progress, obsidian.every),
        (2, 4, 30)
    );
}

#[test]
fn a_report_for_a_day_already_over_is_ignored() {
    let mut ledger = fresh();

    ledger.report(
        "anki",
        "2026-10-05".parse().unwrap(),
        90,
        None,
        at("2026-10-07T10:00-07:00"),
    );

    assert_eq!(ledger.bank(), 0);
}

#[test]
fn a_workout_report_carries_its_session_name_into_the_log() {
    let mut ledger = fresh();
    let day = "2026-10-07".parse().unwrap();

    ledger.report(
        "workout",
        day,
        16,
        Some("Fitbod upper body"),
        at("2026-10-07T15:00-07:00"),
    );

    let today = ledger.today(at("2026-10-07T15:10-07:00"));
    assert_eq!(ledger.bank(), 1);
    assert!(
        matches!(&today.log[0], voucher_ledger::Entry::Earned { title, .. } if title == "Fitbod upper body")
    );
}

#[test]
fn each_device_reports_its_own_running_total_and_they_add_up() {
    let mut ledger = fresh();
    let day = "2026-10-07".parse().unwrap();

    ledger.report_from(
        "phone",
        "obsidian",
        day,
        20,
        None,
        at("2026-10-07T10:00-07:00"),
    );
    ledger.report_from(
        "laptop",
        "obsidian",
        day,
        15,
        None,
        at("2026-10-07T10:05-07:00"),
    );
    ledger.report_from(
        "phone",
        "obsidian",
        day,
        25,
        None,
        at("2026-10-07T11:00-07:00"),
    );

    // 25 + 15 = 40 minutes: one Voucher at 30, 10 toward the next.
    let today = ledger.today(at("2026-10-07T11:05-07:00"));
    let obsidian = today.sources.iter().find(|s| s.id == "obsidian").unwrap();
    assert_eq!((obsidian.earned, obsidian.progress), (1, 10));
}

#[test]
fn a_phone_and_a_tablet_reading_one_watch_pay_its_workout_and_steps_once() {
    let mut ledger = fresh();
    let day = "2026-10-07".parse().unwrap();
    let noon = at("2026-10-07T12:00-07:00");
    ledger.setup(vec![Change::Source { id: "steps".into(), on: true, every: 2000 }], false, noon);

    // Both see the same 19 zone minutes and 4,100 steps from Health Connect.
    for (device, moment) in [("phone", "2026-10-07T16:00-07:00"), ("tablet", "2026-10-07T16:05-07:00")] {
        ledger.report_from(device, "workout", day, 19, None, at(moment));
        ledger.report_from(device, "steps", day, 4100, None, at(moment));
    }
    // The tablet syncs a later walk first; the phone catches up to the same total.
    ledger.report_from("tablet", "steps", day, 6200, None, at("2026-10-07T17:00-07:00"));
    ledger.report_from("phone", "steps", day, 6200, None, at("2026-10-07T17:05-07:00"));

    let today = ledger.today(at("2026-10-07T17:10-07:00"));
    let source = |id: &str| today.sources.iter().find(|s| s.id == id).map(|s| (s.earned, s.progress)).unwrap();
    assert_eq!(source("workout"), (1, 4));
    assert_eq!(source("steps"), (3, 200));
}

#[test]
fn adding_an_app_to_a_source_waits_for_morning_and_removing_one_applies_now() {
    let mut ledger = fresh();
    let more = vec![
        "md.obsidian".to_string(),
        "win:Obsidian.exe".to_string(),
        "win:ObsidianPortable.exe".to_string(),
    ];

    let effect = ledger.request(
        Change::SourceApps {
            id: "obsidian".into(),
            packages: more.clone(),
            labels: BTreeMap::new(),
        },
        at("2026-10-07T10:00-07:00"),
    );
    assert!(matches!(effect, Effect::At(_)));
    assert_eq!(
        ledger.settings(at("2026-10-08T06:00-07:00")).sources["obsidian"].packages,
        more
    );

    let fewer = vec!["win:Obsidian.exe".to_string()];
    let effect = ledger.request(
        Change::SourceApps {
            id: "obsidian".into(),
            packages: fewer.clone(),
            labels: BTreeMap::new(),
        },
        at("2026-10-08T07:00-07:00"),
    );
    assert_eq!(effect, Effect::Now);
    assert_eq!(
        ledger.settings(at("2026-10-08T07:00-07:00")).sources["obsidian"].packages,
        fewer
    );
}

#[test]
fn a_list_that_drops_one_member_and_adds_another_drops_it_now_and_adds_at_morning() {
    let mut ledger = with_plans();
    let (a, b) = ("cal:me@example.com|Plans".to_string(), "cal:me@example.com|Friends".to_string());
    let swap = |packages: Vec<String>| Change::SourceApps { id: "plans".into(), packages, labels: BTreeMap::new() };
    // One request: Plans leaves now, Friends waits for the morning.
    let effect = ledger.request(swap(vec![b.clone()]), at("2026-10-07T13:00-07:00"));
    assert!(matches!(effect, Effect::At(_)));
    assert!(ledger.settings(at("2026-10-07T13:00-07:00")).sources["plans"].packages.is_empty());
    assert_eq!(ledger.settings(at("2026-10-08T06:00-07:00")).sources["plans"].packages, vec![b.clone()]);

    // Friends running and Plans waiting, as the sheet saw them before 06:00.
    // Saved just after 06:00, when Plans has started, a list taking Friends
    // out and keeping Plans drops Friends now and keeps Plans running, not
    // waiting another Day.
    ledger.request(swap(vec![b.clone(), a.clone()]), at("2026-10-08T07:00-07:00"));
    ledger.request(swap(vec![a.clone()]), at("2026-10-09T06:30-07:00"));
    assert!(ledger.pending(at("2026-10-09T06:30-07:00")).is_empty());
    assert_eq!(ledger.settings(at("2026-10-09T06:30-07:00")).sources["plans"].packages, vec![a.clone()]);
}

#[test]
fn a_list_that_drops_a_running_member_and_keeps_a_waiting_one_loses_neither() {
    let mut ledger = with_plans();
    let (a, b) = ("cal:me@example.com|Plans".to_string(), "cal:me@example.com|Friends".to_string());
    let swap = |packages: Vec<String>| Change::SourceApps { id: "plans".into(), packages, labels: BTreeMap::new() };
    ledger.request(swap(vec![a.clone(), b.clone()]), at("2026-10-07T13:00-07:00"));
    // Plans out, Friends still wanted: one request, so Friends can't be lost between two.
    ledger.request(swap(vec![b.clone()]), at("2026-10-07T14:00-07:00"));
    assert!(ledger.settings(at("2026-10-07T14:00-07:00")).sources["plans"].packages.is_empty());
    assert_eq!(ledger.settings(at("2026-10-08T06:00-07:00")).sources["plans"].packages, vec![b]);
}

#[test]
fn steps_earn_by_the_step_once_switched_on() {
    let mut ledger = fresh();
    let day = "2026-10-07".parse().unwrap();
    let noon = at("2026-10-07T12:00-07:00");
    // Off by default: steps reported then earn nothing.
    ledger.report_from("phone", "steps", day, 2500, None, noon);
    assert_eq!(ledger.bank(), 0);

    ledger.setup(
        vec![Change::Source {
            id: "steps".into(),
            on: true,
            every: 2000,
        }],
        false,
        noon,
    );
    ledger.report_from(
        "phone",
        "steps",
        day,
        4500,
        None,
        at("2026-10-07T13:00-07:00"),
    );

    // 4,500 steps reported after switching on: the 2,000 more since the
    // last report earn one Voucher.
    let today = ledger.today(at("2026-10-07T13:05-07:00"));
    let steps = today.sources.iter().find(|s| s.id == "steps").unwrap();
    assert_eq!(ledger.bank(), 1);
    assert_eq!(steps.earned, 1);
}

fn group(name: &str, packages: &[&str]) -> Source {
    Source {
        name: name.into(),
        kind: SourceKind::Focus,
        on: true,
        every: 30,
        packages: packages.iter().map(|p| p.to_string()).collect(),
        labels: BTreeMap::new(),
        max_heart_rate: None,
        workout_heart_rate: None,
        color: None,
    }
}

#[test]
fn a_new_group_waits_for_morning_then_its_apps_add_up_toward_one_voucher() {
    let mut ledger = fresh();
    let effect = ledger.request(
        Change::AddSource {
            id: "chinese".into(),
            source: group("Chinese", &["com.pleco.chinesesystem", "com.duolingo"]),
        },
        at("2026-10-07T10:00-07:00"),
    );
    assert!(matches!(effect, Effect::At(_)));

    // The phone sends the group's running total: 20 min of Pleco, then 10 of Duolingo.
    let day = "2026-10-08".parse().unwrap();
    ledger.report("chinese", day, 20, None, at("2026-10-08T09:00-07:00"));
    assert_eq!(ledger.bank(), 0);
    ledger.report("chinese", day, 30, None, at("2026-10-08T09:10-07:00"));
    assert_eq!(ledger.bank(), 1);
    assert_eq!(
        ledger.settings(at("2026-10-08T09:10-07:00")).sources["chinese"].name,
        "Chinese"
    );
}

#[test]
fn a_new_group_still_waiting_can_be_edited_or_cancelled_before_it_starts() {
    let mut ledger = fresh();
    let first = ledger.request(
        Change::AddSource {
            id: "chinese".into(),
            source: group("Chinese", &["com.pleco.chinesesystem"]),
        },
        at("2026-10-07T10:00-07:00"),
    );
    // Sending it again with the same id replaces the waiting one, and it
    // still starts at the same morning: editing it earns nothing sooner.
    let mut edited = group("Mandarin", &["com.pleco.chinesesystem", "com.duolingo"]);
    edited.every = 20;
    let second = ledger.request(
        Change::AddSource {
            id: "chinese".into(),
            source: edited.clone(),
        },
        at("2026-10-07T21:00-07:00"),
    );
    assert_eq!(first, second);
    let pending = ledger.pending(at("2026-10-07T21:00-07:00")).to_vec();
    assert_eq!(pending.len(), 1);
    assert!(
        !ledger
            .settings(at("2026-10-08T05:59-07:00"))
            .sources
            .contains_key("chinese")
    );
    assert_eq!(
        ledger.settings(at("2026-10-08T06:00-07:00")).sources["chinese"],
        edited
    );

    // Cancelling one that hasn't started leaves no source behind.
    let mut ledger = fresh();
    ledger.request(
        Change::AddSource {
            id: "chinese".into(),
            source: group("Chinese", &["com.pleco.chinesesystem"]),
        },
        at("2026-10-07T10:00-07:00"),
    );
    let (change, _) = ledger.pending(at("2026-10-07T11:00-07:00"))[0].clone();
    assert!(ledger.cancel_pending_of(0, &change, at("2026-10-07T11:00-07:00")));
    assert!(
        !ledger
            .settings(at("2026-10-08T07:00-07:00"))
            .sources
            .contains_key("chinese")
    );
}

#[test]
fn an_app_already_in_one_group_is_left_out_of_another() {
    let mut ledger = fresh();
    ledger.request(
        Change::AddSource {
            id: "notes".into(),
            source: group("Notes", &["md.obsidian", "com.samsung.android.app.notes"]),
        },
        at("2026-10-07T10:00-07:00"),
    );
    let settings = ledger.settings(at("2026-10-08T06:00-07:00"));
    assert_eq!(
        settings.sources["notes"].packages,
        ["com.samsung.android.app.notes"]
    );
    assert_eq!(settings.sources["obsidian"].packages[0], "md.obsidian");
}

#[test]
fn a_site_member_round_trips_and_only_one_group_can_count_it() {
    let mut ledger = fresh();
    let mut reading = group(
        "Reading online",
        &["site:readwise.io", "com.readermobile.web"],
    );
    reading
        .labels
        .insert("site:readwise.io".into(), "readwise.io".into());
    ledger.request(
        Change::AddSource {
            id: "online".into(),
            source: reading,
        },
        at("2026-10-07T10:00-07:00"),
    );
    // Another group asking for the same site later doesn't get it.
    ledger.request(
        Change::SourceApps {
            id: "obsidian".into(),
            packages: vec!["md.obsidian".into(), "site:readwise.io".into()],
            labels: BTreeMap::new(),
        },
        at("2026-10-08T07:00-07:00"),
    );

    let saved = ledger.save();
    let mut ledger = Ledger::load(&saved, SigningKey::from_bytes(&[7; 32])).unwrap();
    let settings = ledger.settings(at("2026-10-09T06:00-07:00"));
    let online = &settings.sources["online"];
    assert_eq!(
        online.packages,
        ["site:readwise.io", "com.readermobile.web"]
    );
    assert_eq!(online.labels["site:readwise.io"], "readwise.io");
    assert_eq!(settings.sources["obsidian"].packages, ["md.obsidian"]);
}

#[test]
fn a_replaced_waiting_group_change_doesnt_jump_an_earlier_claim() {
    let mut ledger = fresh();
    let apps = |id: &str, packages: &[&str]| Change::SourceApps {
        id: id.into(),
        packages: packages.iter().map(|p| p.to_string()).collect(),
        labels: BTreeMap::new(),
    };
    let obsidian = ledger.settings(at("2026-10-07T10:00-07:00")).sources["obsidian"].packages.clone();
    let reading = ledger.settings(at("2026-10-07T10:00-07:00")).sources["reading"].packages.clone();
    fn with<'a>(base: &'a [String], more: &[&'a str]) -> Vec<&'a str> {
        base.iter().map(String::as_str).chain(more.iter().copied()).collect()
    }
    // Obsidian asks for X, then Reading for Y, then Obsidian for X and Y.
    ledger.request(apps("obsidian", &with(&obsidian, &["app.x"])), at("2026-10-07T10:00-07:00"));
    ledger.request(apps("reading", &with(&reading, &["app.y"])), at("2026-10-07T10:01-07:00"));
    ledger.request(apps("obsidian", &with(&obsidian, &["app.x", "app.y"])), at("2026-10-07T10:02-07:00"));

    let settings = ledger.settings(at("2026-10-08T06:00-07:00"));
    assert!(settings.sources["obsidian"].packages.contains(&"app.x".to_string()));
    assert!(!settings.sources["obsidian"].packages.contains(&"app.y".to_string()));
    assert!(settings.sources["reading"].packages.contains(&"app.y".to_string()));
}

#[test]
fn an_edited_new_source_keeps_its_place_in_the_queue() {
    let mut ledger = fresh();
    let add = |id: &str, source: Source| Change::AddSource { id: id.into(), source };
    let first = ledger.request(add("chinese", group("Chinese", &["com.pleco.chinesesystem"])), at("2026-10-07T10:00-07:00"));
    ledger.request(add("drawing", group("Drawing", &["com.ibis.paint"])), at("2026-10-07T10:01-07:00"));
    let mut recolored = group("Chinese", &["com.pleco.chinesesystem"]);
    recolored.color = Some("#ae94d2".into());
    let second = ledger.request(add("chinese", recolored.clone()), at("2026-10-07T21:00-07:00"));

    // Still first, still starting the same morning, now in its new color.
    assert_eq!(first, second);
    let pending = ledger.pending(at("2026-10-07T21:00-07:00")).to_vec();
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0].0, add("chinese", recolored.clone()));
    assert!(matches!(&pending[1].0, Change::AddSource { id, .. } if id == "drawing"));
    assert_eq!(ledger.settings(at("2026-10-08T06:00-07:00")).sources["chinese"], recolored);
}

#[test]
fn an_edited_new_source_keeps_its_apps_but_not_ones_another_waiting_change_asked_for_first() {
    let mut ledger = fresh();
    let add = |id: &str, packages: &[&str]| Change::AddSource { id: id.into(), source: group(id, packages) };
    // Chinese asks for Pleco; Language asks for Pleco too, and Duolingo.
    ledger.request(add("chinese", &["com.pleco.chinesesystem"]), at("2026-10-07T10:00-07:00"));
    ledger.request(add("language", &["com.pleco.chinesesystem", "com.duolingo"]), at("2026-10-07T10:01-07:00"));
    // Chinese, edited in its earlier place, asks for Duolingo as well.
    ledger.request(add("chinese", &["com.pleco.chinesesystem", "com.duolingo"]), at("2026-10-07T10:02-07:00"));

    let settings = ledger.settings(at("2026-10-08T06:00-07:00"));
    // Pleco was Chinese's first, so it stays; Duolingo was Language's first.
    assert_eq!(settings.sources["chinese"].packages, ["com.pleco.chinesesystem"]);
    assert_eq!(settings.sources["language"].packages, ["com.duolingo"]);
}

#[test]
fn waiting_changes_that_will_never_apply_dont_keep_apps_from_an_edited_new_source() {
    let mut ledger = fresh();
    let now = at("2026-10-07T10:00-07:00");
    let anki = ledger.settings(now).sources["anki"].packages.clone();
    let mut anki_more: Vec<String> = anki.clone();
    anki_more.push("app.b".into());
    // Anki asks for B, then is deleted; its waiting apps change stays behind.
    ledger.request(Change::SourceApps { id: "anki".into(), packages: anki_more, labels: BTreeMap::new() }, now);
    ledger.request(Change::DeleteSource("anki".into()), now);
    // A new source named like a running one asks for C; it will never start.
    ledger.request(Change::AddSource { id: "obsidian".into(), source: group("Obsidian", &["app.c"]) }, now);
    ledger.request(Change::AddSource { id: "chinese".into(), source: group("Chinese", &["app.a"]) }, now);
    ledger.request(Change::AddSource { id: "chinese".into(), source: group("Chinese", &["app.a", "app.b", "app.c"]) }, now);

    let settings = ledger.settings(at("2026-10-08T06:00-07:00"));
    assert_eq!(settings.sources["chinese"].packages, ["app.a", "app.b", "app.c"]);
}

#[test]
fn renaming_or_deleting_a_group_applies_now() {
    let mut ledger = fresh();
    let now = at("2026-10-07T10:00-07:00");
    let renamed = ledger.request(
        Change::RenameSource {
            id: "reading".into(),
            name: "Books".into(),
        },
        now,
    );
    let deleted = ledger.request(Change::DeleteSource("anki".into()), now);

    assert_eq!((renamed, deleted), (Effect::Now, Effect::Now));
    let settings = ledger.settings(now);
    assert_eq!(settings.sources["reading"].name, "Books");
    assert!(!settings.sources.contains_key("anki"));
}

#[test]
fn a_service_taken_out_of_the_tasks_group_stops_earning() {
    let mut ledger = fresh();
    ledger.request(
        Change::SourceApps {
            id: "tasks".into(),
            packages: vec!["todoist".into()],
            labels: BTreeMap::new(),
        },
        at("2026-10-07T07:00-07:00"),
    );
    ledger.record(
        &[
            done("todoist:a", "2026-10-07T08:00-07:00"),
            done("clickup:b", "2026-10-07T08:00-07:00"),
        ],
        at("2026-10-07T08:01-07:00"),
    );
    assert_eq!(ledger.bank(), 1);
    assert_eq!(
        ledger.settings(at("2026-10-07T08:01-07:00")).sources["tasks"].labels["todoist"],
        "Todoist"
    );
}

#[test]
fn sources_saved_before_groups_load_as_groups() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved["settings"]["sources"] = serde_json::json!({
        "todoist": { "kind": "tasks", "on": true, "every": 1, "color": "#123456" },
        "clickup": { "kind": "tasks", "on": false, "every": 1 },
        "moonreader": { "kind": "focus", "on": true, "every": 30, "packages": ["com.flyersoft.moonreaderp"] },
        "app.pleco": { "kind": "focus", "on": true, "every": 30, "packages": ["com.pleco.chinesesystem"] }
    });
    saved["pending"] = serde_json::json!([[{ "Source": { "id": "clickup", "on": true, "every": 1 } }, "2026-10-08T13:00:00Z"]]);

    let mut ledger = Ledger::load(&saved.to_string(), SigningKey::from_bytes(&[7; 32])).unwrap();
    let settings = ledger.settings(at("2026-10-07T10:00-07:00")).clone();

    let tasks = &settings.sources["tasks"];
    assert_eq!((tasks.name.as_str(), tasks.on), ("Tasks", true));
    // Only the service that was earning joins; the waiting switch-on carries over.
    assert_eq!(tasks.packages, ["todoist"]);
    assert_eq!(tasks.color.as_deref(), Some("#123456"));
    assert!(!settings.sources.contains_key("todoist"));
    assert_eq!(settings.sources["moonreader"].name, "Moon+ Reader");
    assert_eq!(
        settings.sources["moonreader"].labels["com.flyersoft.moonreaderp"],
        "Moon+ Reader Pro"
    );
    assert_eq!(settings.sources["app.pleco"].name, "pleco");
    assert!(matches!(
        &ledger.pending(at("2026-10-07T10:00-07:00"))[0].0,
        Change::Source { id, .. } if id == "tasks"
    ));
}

#[test]
fn deleting_a_group_clears_its_waiting_changes() {
    let mut ledger = fresh();
    let now = at("2026-10-07T10:00-07:00");
    let mut anki = ledger.settings(now).sources["anki"].packages.clone();
    anki.push("app.b".into());
    let reading = ledger.settings(now).sources["reading"].every;
    // Anki and Reading each wait to earn faster; Anki also waits to count B.
    ledger.request(Change::Source { id: "anki".into(), on: true, every: 5 }, now);
    ledger.request(Change::SourceApps { id: "anki".into(), packages: anki, labels: BTreeMap::new() }, now);
    ledger.request(Change::Source { id: "reading".into(), on: true, every: reading - 1 }, now);

    ledger.request(Change::DeleteSource("anki".into()), now);
    let pending = ledger.pending(now).to_vec();
    assert_eq!(pending.len(), 1);
    assert!(matches!(&pending[0].0, Change::Source { id, .. } if id == "reading"));
}

#[test]
fn a_report_for_yesterday_after_the_day_turned_counts_on_yesterday() {
    let mut ledger = fresh();
    let yesterday = "2026-10-07".parse().unwrap();
    let now = at("2026-10-08T06:10-07:00");

    ledger.report_from("phone", "obsidian", yesterday, 30, None, now);

    let history = ledger.history(2, now);
    assert_eq!((history[0].earned, history[0].by_source.get("obsidian")), (1, Some(&1)));
    assert_eq!((history[1].earned, history[1].by_source.get("obsidian")), (0, None));
}

#[test]
fn plans_start_off_and_pay_checked_in_minutes_once_a_calendar_is_on() {
    let mut ledger = fresh();
    let day = "2026-10-07".parse().unwrap();
    let noon = at("2026-10-07T12:00-07:00");
    let plans = &ledger.settings(noon).sources["plans"];
    assert_eq!((plans.kind, plans.on, plans.every), (SourceKind::Plans, false, 30));
    assert!(plans.packages.is_empty());
    // Off: a plan reported now earns nothing.
    ledger.report_plan("plans", "lunch", at("2026-10-07T10:30-07:00"), at("2026-10-07T11:30-07:00"), None, noon);
    assert_eq!(ledger.bank(), 0);

    ledger.setup(
        vec![
            Change::SourceApps {
                id: "plans".into(),
                packages: vec!["cal:me@example.com|Plans".into()],
                labels: BTreeMap::from([("cal:me@example.com|Plans".into(), "Plans".into())]),
            },
            Change::Source { id: "plans".into(), on: true, every: 30 },
        ],
        false,
        noon,
    );
    assert_eq!(ledger.settings(noon).sources["plans"].packages, ["cal:me@example.com|Plans"]);

    // A two-hour dinner the phone checked in to ends and is reported.
    let evening = at("2026-10-07T21:00-07:00");
    ledger.report_plan("plans", "dinner", at("2026-10-07T18:30-07:00"), at("2026-10-07T20:30-07:00"), None, evening);
    assert_eq!(ledger.bank(), 4);
    let today = ledger.today(evening);
    let plans = today.sources.iter().find(|s| s.id == "plans").unwrap();
    assert_eq!(plans.earned, 4);
    let log = ledger.day(day, evening);
    // Each Voucher is logged with the minutes it stands for, as for Focus.
    assert!(log.log.iter().all(|e| format!("{e:?}").contains("30 min of showing up")), "{:?}", log.log);
}

/// A Ledger with Plans on, at noon on 2026-10-07.
fn with_plans() -> Ledger {
    let mut ledger = fresh();
    ledger.setup(
        vec![
            Change::SourceApps { id: "plans".into(), packages: vec!["cal:me@example.com|Plans".into()], labels: BTreeMap::new() },
            Change::Source { id: "plans".into(), on: true, every: 30 },
        ],
        false,
        at("2026-10-07T12:00-07:00"),
    );
    ledger
}

#[test]
fn a_plan_pays_once_whichever_device_sends_it_and_however_often() {
    let mut ledger = with_plans();
    let (begin, end) = (at("2026-10-07T18:00-07:00"), at("2026-10-07T19:00-07:00"));
    ledger.report_plan("plans", "p1", begin, end, None, at("2026-10-07T19:05-07:00"));
    assert_eq!(ledger.bank(), 2);
    // The tablet checked in too; the phone resends after a lost reply.
    ledger.report_plan("plans", "p1", begin, end, None, at("2026-10-07T19:10-07:00"));
    ledger.report_plan("plans", "p1", begin, end, None, at("2026-10-08T07:00-07:00"));
    assert_eq!(ledger.bank(), 2);
    // A second plan adds to the first: 60 + 45 minutes is 3 Vouchers.
    ledger.report_plan("plans", "p2", at("2026-10-07T20:00-07:00"), at("2026-10-07T20:45-07:00"), None, at("2026-10-07T21:00-07:00"));
    assert_eq!(ledger.bank(), 3);
}

#[test]
fn a_plan_paid_before_curfews_end_moved_doesnt_pay_again_on_the_other_day() {
    let mut ledger = with_plans();
    // 05:05 to 05:35 on 2026-10-08 belongs to 2026-10-07, whose Day runs to 06:00.
    let (begin, end) = (at("2026-10-08T05:05-07:00"), at("2026-10-08T05:35-07:00"));
    ledger.report_plan("plans", "early", begin, end, None, at("2026-10-08T05:40-07:00"));
    assert_eq!(ledger.bank(), 1);
    let on = |l: &mut Ledger, day: &str| l.history(3, at("2026-10-08T05:40-07:00")).iter().find(|d| d.day.to_string() == day).and_then(|d| d.by_source.get("plans").copied());
    assert_eq!(on(&mut ledger, "2026-10-07"), Some(1));
    // Curfew's end moves to 05:00, so by the new rules the plan began on 2026-10-08.
    ledger.request(Change::Curfew { start: time(22, 0, 0, 0), end: time(5, 0, 0, 0) }, at("2026-10-08T05:45-07:00"));
    let later = at("2026-10-09T05:30-07:00");
    assert_eq!(ledger.settings(later).curfew_end, time(5, 0, 0, 0));
    ledger.report_plan("plans", "early", begin, end, None, at("2026-10-08T12:00-07:00"));
    ledger.report_plan("plans", "early", begin, end, None, later);
    assert_eq!(ledger.bank(), 1);
}

#[test]
fn a_late_check_in_pays_only_from_then_to_the_end() {
    let (begin, end) = (at("2026-10-07T18:00-07:00"), at("2026-10-07T20:00-07:00"));
    let after = at("2026-10-07T20:05-07:00");
    let paid = |checked_in: &str| {
        let mut ledger = with_plans();
        ledger.report_plan("plans", "p1", begin, end, Some(at(checked_in)), after);
        ledger.bank()
    };
    // Up to ten minutes early, or as it starts: the whole two hours, and no more.
    assert_eq!(paid("2026-10-07T17:50-07:00"), 4);
    assert_eq!(paid("2026-10-07T18:00-07:00"), 4);
    // No grace: 119 minutes are 3 Vouchers, and the last 25 are none.
    assert_eq!(paid("2026-10-07T18:01-07:00"), 3);
    assert_eq!(paid("2026-10-07T19:00-07:00"), 2);
    assert_eq!(paid("2026-10-07T19:35-07:00"), 0);
    // Never after it ended.
    assert_eq!(paid("2026-10-07T20:00-07:00"), 0);
}

#[test]
fn the_earliest_check_in_counts_whichever_device_reports_first() {
    let mut ledger = with_plans();
    let (begin, end) = (at("2026-10-07T18:00-07:00"), at("2026-10-07T20:00-07:00"));
    let (on_time, late) = (Some(at("2026-10-07T17:55-07:00")), Some(at("2026-10-07T19:00-07:00")));
    ledger.report_plan("plans", "p1", begin, end, late, at("2026-10-07T20:01-07:00"));
    assert_eq!(ledger.bank(), 2);
    // The other device's earlier check-in adds what the late one missed, once, across a restart.
    let mut ledger = Ledger::load(&ledger.save(), SigningKey::from_bytes(&[7; 32])).unwrap();
    ledger.report_plan("plans", "p1", begin, end, on_time, at("2026-10-07T20:02-07:00"));
    assert_eq!(ledger.bank(), 4);
    ledger.report_plan("plans", "p1", begin, end, on_time, at("2026-10-07T20:03-07:00"));
    ledger.report_plan("plans", "p1", begin, end, late, at("2026-10-07T20:04-07:00"));
    assert_eq!(ledger.bank(), 4);
}

#[test]
fn a_plan_first_reported_in_unpaid_curfew_isnt_paid_by_another_device_in_the_morning() {
    let mut ledger = with_plans();
    ledger.request(Change::EarnInCurfew(false), at("2026-10-07T12:01-07:00"));
    let (begin, end) = (at("2026-10-07T21:00-07:00"), at("2026-10-07T23:00-07:00"));
    ledger.report_plan("plans", "p1", begin, end, Some(at("2026-10-07T21:30-07:00")), at("2026-10-07T23:05-07:00"));
    ledger.report_plan("plans", "p1", begin, end, Some(begin), at("2026-10-08T07:00-07:00"));
    assert_eq!(ledger.bank(), 0);
}

#[test]
fn a_plan_paid_before_minutes_were_kept_is_never_added_to() {
    let mut ledger = with_plans();
    let (begin, end) = (at("2026-10-07T18:00-07:00"), at("2026-10-07T20:00-07:00"));
    ledger.report_plan("plans", "p1", begin, end, None, at("2026-10-07T20:01-07:00"));
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved.as_object_mut().unwrap().remove("plans_minutes");
    let mut older = Ledger::load(&saved.to_string(), SigningKey::from_bytes(&[7; 32])).unwrap();
    older.report_plan("plans", "p1", begin, end, None, at("2026-10-07T20:05-07:00"));
    assert_eq!(older.bank(), 4);
}

#[test]
fn only_an_ended_recent_plan_of_a_day_or_less_on_a_plans_source_counts() {
    let mut ledger = with_plans();
    let now = at("2026-10-07T20:00-07:00");
    // Not over yet.
    ledger.report_plan("plans", "a", at("2026-10-07T19:00-07:00"), at("2026-10-07T21:00-07:00"), None, now);
    // Longer than a day.
    ledger.report_plan("plans", "b", at("2026-10-05T19:00-07:00"), at("2026-10-07T19:00-07:00"), None, now);
    // Began two Days ago.
    ledger.report_plan("plans", "c", at("2026-10-06T05:00-07:00"), at("2026-10-06T06:30-07:00"), None, now);
    // Not a Plans source.
    ledger.report_plan("obsidian", "d", at("2026-10-07T18:00-07:00"), at("2026-10-07T19:00-07:00"), None, now);
    // A running total for Plans, as other sources send, is refused.
    ledger.report("plans", "2026-10-07".parse().unwrap(), 120, None, now);
    assert_eq!(ledger.bank(), 0);
}

#[test]
fn paid_plans_survive_a_restart_and_an_older_ledger_loads_without_them() {
    let mut ledger = with_plans();
    let (begin, end) = (at("2026-10-07T18:00-07:00"), at("2026-10-07T19:00-07:00"));
    ledger.report_plan("plans", "p1", begin, end, None, at("2026-10-07T19:05-07:00"));
    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut reloaded = Ledger::load(&ledger.save(), key()).unwrap();
    reloaded.report_plan("plans", "p1", begin, end, None, at("2026-10-07T19:10-07:00"));
    assert_eq!(reloaded.bank(), 2);

    let mut saved: serde_json::Value = serde_json::from_str(&with_plans().save()).unwrap();
    saved.as_object_mut().unwrap().remove("plans_paid");
    let mut older = Ledger::load(&saved.to_string(), key()).unwrap();
    older.report_plan("plans", "p1", begin, end, None, at("2026-10-07T19:05-07:00"));
    assert_eq!(older.bank(), 2);
}

#[test]
fn a_new_plans_calendar_waits_for_morning() {
    let mut ledger = fresh();
    let effect = ledger.request(
        Change::SourceApps {
            id: "plans".into(),
            packages: vec!["cal:me@example.com|Plans".into()],
            labels: BTreeMap::new(),
        },
        at("2026-10-07T10:00-07:00"),
    );
    assert!(matches!(effect, Effect::At(_)));
    assert!(ledger.settings(at("2026-10-07T23:00-07:00")).sources["plans"].packages.is_empty());
    assert_eq!(
        ledger.settings(at("2026-10-08T06:01-07:00")).sources["plans"].packages,
        ["cal:me@example.com|Plans"]
    );
}

#[test]
fn a_ledger_saved_before_plans_gets_a_plans_source_switched_off_once() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved.as_object_mut().unwrap().remove("plans");
    saved["settings"]["sources"].as_object_mut().unwrap().remove("plans");

    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    let now = at("2026-10-07T10:00-07:00");
    let plans = ledger.settings(now).sources["plans"].clone();
    assert_eq!((plans.name.as_str(), plans.kind, plans.on, plans.every), ("Showing up", SourceKind::Plans, false, 30));

    // Deleted later, it doesn't come back on the next load.
    ledger.request(Change::DeleteSource("plans".into()), now);
    let mut again = Ledger::load(&ledger.save(), key()).unwrap();
    assert!(!again.settings(now).sources.contains_key("plans"));
}

#[test]
fn a_plans_source_still_called_plans_is_renamed_showing_up_once() {
    let mut ledger = fresh();
    let now = at("2026-10-07T10:00-07:00");
    // A second one, waiting for the morning, and a third the user named.
    let plans = |name: &str| Source { name: name.into(), kind: SourceKind::Plans, ..group(name, &[]) };
    ledger.request(Change::AddSource { id: "plans-2".into(), source: plans("Plans") }, now);
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved.as_object_mut().unwrap().remove("showing_up");
    saved["settings"]["sources"]["plans"]["name"] = "Plans".into();
    saved["settings"]["sources"]["dinners"] = serde_json::to_value(plans("Dinners")).unwrap();
    // An unnamed one is named by its kind, whatever its id.
    saved["settings"]["sources"]["plans-9"] = serde_json::to_value(plans("")).unwrap();

    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    let sources = ledger.settings(now).sources.clone();
    assert_eq!(sources["plans"].name, "Showing up");
    assert_eq!(sources["dinners"].name, "Dinners");
    assert_eq!(sources["plans-9"].name, "Showing up");
    let morning = at("2026-10-08T06:01-07:00");
    assert_eq!(ledger.settings(morning).sources["plans-2"].name, "Showing up");

    // "Plans" chosen again afterwards stays.
    ledger.request(Change::RenameSource { id: "plans".into(), name: "Plans".into() }, morning);
    let mut again = Ledger::load(&ledger.save(), key()).unwrap();
    assert_eq!(again.settings(morning).sources["plans"].name, "Plans");
}

#[test]
fn an_older_ledger_with_its_own_plans_group_keeps_it_and_plans_takes_a_spare_id() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved.as_object_mut().unwrap().remove("plans");
    let sources = saved["settings"]["sources"].as_object_mut().unwrap();
    sources.remove("plans");
    // A group of apps the user called Plans, and another waiting to start as plans-2.
    sources.insert("plans".into(), serde_json::to_value(group("Plans", &["com.todo.app"])).unwrap());
    saved["pending"] = serde_json::json!([[{ "AddSource": { "id": "plans-2", "source": group("Plans 2", &["com.other"]) } }, "2026-10-08T13:00:00Z"]]);

    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    let now = at("2026-10-07T10:00-07:00");
    let sources = ledger.settings(now).sources.clone();
    assert_eq!(sources["plans"].kind, SourceKind::Focus);
    assert_eq!(sources["plans"].packages, ["com.todo.app"]);
    assert_eq!((sources["plans-3"].kind, sources["plans-3"].on), (SourceKind::Plans, false));
    // The waiting group still starts in the morning under its own id.
    let morning = at("2026-10-08T06:01-07:00");
    assert_eq!(ledger.settings(morning).sources["plans-2"].kind, SourceKind::Focus);
}

#[test]
fn a_paid_plan_doesnt_pay_again_under_a_plans_source_made_later() {
    let mut ledger = with_plans();
    let (begin, end) = (at("2026-10-07T18:00-07:00"), at("2026-10-07T19:00-07:00"));
    ledger.report_plan("plans", "p1", begin, end, None, at("2026-10-07T19:05-07:00"));
    assert_eq!(ledger.bank(), 2);
    let mut other = ledger.settings(at("2026-10-07T19:05-07:00")).sources["plans"].clone();
    other.on = true;
    ledger.setup(vec![Change::AddSource { id: "plans-2".into(), source: other }], false, at("2026-10-07T19:06-07:00"));
    ledger.report_plan("plans-2", "p1", begin, end, None, at("2026-10-07T19:10-07:00"));
    assert_eq!(ledger.bank(), 2);
}
