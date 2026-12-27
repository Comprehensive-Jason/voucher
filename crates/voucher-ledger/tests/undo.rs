//! Undoing a finished task takes back what it counted for.

use ed25519_dalek::SigningKey;
use jiff::{Timestamp, civil::time, tz::TimeZone};
use voucher_ledger::{Completion, Ledger, Scheduled, Settings, Undone, default_sources};

fn at(moment: &str) -> Timestamp {
    format!("2026-10-07T{moment}-07:00").parse().unwrap()
}

fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn fresh(bank_limit: u32, earn_in_curfew: bool) -> Ledger {
    let settings = Settings {
        time_zone: TimeZone::get("America/Los_Angeles").unwrap(),
        bank_limit,
        unlock_minutes: 10,
        curfew_start: time(22, 0, 0, 0),
        curfew_end: time(6, 0, 0, 0),
        morning_boundary: time(6, 0, 0, 0),
        daily_goal: 16,
        earn_in_curfew,
        sources: default_sources(),
        blocklists: voucher_ledger::default_blocklists(),
        released_devices: Default::default(),
    };
    Ledger::new(settings, key(), "2026-10-01T00:00-07:00".parse().unwrap())
}

fn finish(ledger: &mut Ledger, task: &str, moment: &str, minutes: u32) {
    let done = Completion {
        task: format!("todoist:{task}"),
        title: task.into(),
        at: at(moment),
        minutes,
    };
    ledger.record(&[done], at(moment));
}

fn undo(ledger: &mut Ledger, task: &str, moment: &str) {
    let undone = Undone {
        task: format!("todoist:{task}"),
        at: at(moment),
    };
    ledger.undo(&[undone], at("20:00"));
}

/// The Bank, the Day's score, its log's length, and Tasks' progress.
fn stands(ledger: &mut Ledger) -> (u32, u32, usize, u32) {
    let day = ledger.today(at("20:00"));
    let tasks = day.sources.iter().find(|s| s.id == "tasks").unwrap();
    (ledger.bank(), day.earned, day.log.len(), tasks.progress)
}

#[test]
fn an_undone_task_leaves_no_trace_however_often_its_undoing_is_seen() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "kept", "08:00", 40);
    let before = stands(&mut ledger);
    finish(&mut ledger, "slip", "09:00", 75);
    assert_eq!(stands(&mut ledger), (3, 3, 3, 25));

    undo(&mut ledger, "slip", "09:00");
    assert_eq!(stands(&mut ledger), before);
    undo(&mut ledger, "slip", "09:00");
    assert_eq!(stands(&mut ledger), before);
}

#[test]
fn undoing_takes_back_a_voucher_the_task_only_helped_earn() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "slip", "08:00", 20);
    finish(&mut ledger, "kept", "09:00", 20);
    assert_eq!(stands(&mut ledger), (1, 1, 1, 10));
    undo(&mut ledger, "slip", "08:00");
    assert_eq!(stands(&mut ledger), (0, 0, 0, 20));
}

#[test]
fn a_task_undone_then_really_done_that_day_counts_again() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "a", "08:00", 30);
    assert!(!ledger.would_earn("todoist:a", at("12:00"), at("12:00")));
    undo(&mut ledger, "a", "08:00");
    assert!(ledger.would_earn("todoist:a", at("12:00"), at("12:00")));
    finish(&mut ledger, "a", "12:00", 60);
    assert_eq!(stands(&mut ledger), (2, 2, 2, 0));
}

#[test]
fn a_voucher_torn_before_the_undoing_is_paid_back_by_the_next_one_earned() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "slip", "08:00", 30);
    ledger.redeem(at("08:01")).unwrap();
    undo(&mut ledger, "slip", "08:00");
    assert_eq!(ledger.bank(), 0);

    let mut ledger = Ledger::load(&ledger.save(), key()).unwrap();
    finish(&mut ledger, "b", "10:00", 60);
    assert_eq!(ledger.bank(), 1);
    assert_eq!(ledger.today(at("20:00")).earned, 2);
}

#[test]
fn undoing_a_task_whose_voucher_the_full_bank_lost_leaves_the_bank_alone() {
    let mut ledger = fresh(1, true);
    finish(&mut ledger, "kept", "08:00", 30);
    finish(&mut ledger, "slip", "09:00", 30);
    assert_eq!(stands(&mut ledger), (1, 2, 2, 0));
    undo(&mut ledger, "slip", "09:00");
    assert_eq!(stands(&mut ledger), (1, 1, 1, 0));
}

#[test]
fn undoing_a_task_done_in_unpaid_curfew_takes_nothing_and_frees_it() {
    let mut ledger = fresh(24, false);
    finish(&mut ledger, "kept", "08:00", 30);
    finish(&mut ledger, "slip", "22:30", 30);
    let undone = Undone {
        task: "todoist:slip".into(),
        at: at("22:30"),
    };
    ledger.undo(&[undone], at("22:31"));
    assert_eq!(ledger.bank(), 1);
    assert!(ledger.would_earn("todoist:slip", at("21:00"), at("22:40")));
}

#[test]
fn an_undone_tasks_time_block_is_no_longer_done() {
    let mut ledger = fresh(24, true);
    let block = Scheduled {
        task: "todoist:a".into(),
        start: at("08:00"),
        minutes: 60,
    };
    ledger.plan("todoist", &[block], (at("00:00"), at("23:59")), at("07:00"));
    finish(&mut ledger, "a", "08:30", 60);
    assert_eq!(ledger.today(at("20:00")).planned[0].done_at, Some(at("08:30")));
    undo(&mut ledger, "a", "08:30");
    assert_eq!(ledger.today(at("20:00")).planned[0].done_at, None);
}

#[test]
fn a_task_counted_before_undoing_existed_stays_counted() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "a", "08:00", 30);
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    let state = saved.as_object_mut().unwrap();
    state.remove("task_credits").unwrap();
    state.remove("owed").unwrap();
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    undo(&mut ledger, "a", "08:00");
    // Ticked again, it doesn't pay a second time either.
    finish(&mut ledger, "a", "12:00", 30);
    assert_eq!(ledger.bank(), 1);
}
