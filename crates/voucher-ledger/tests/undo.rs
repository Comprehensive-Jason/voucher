//! Undoing a finished task takes back what it counted for.

use jiff::{Timestamp, civil::time};
use voucher_ledger::{Change, Completion, Entry, Ledger, Scheduled, Undone};

mod common;
use common::key;

/// A time on the test Day, in Pacific time.
fn at(moment: &str) -> Timestamp {
    common::at(&format!("2026-10-07T{moment}-07:00"))
}

fn fresh(bank_limit: u32, earn_in_curfew: bool) -> Ledger {
    let mut settings = common::settings(bank_limit, 16);
    settings.earn_in_curfew = earn_in_curfew;
    Ledger::new(settings, key(), common::at("2026-10-01T00:00-07:00"))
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
    assert!(!ledger.would_earn("todoist:a", at("12:00"), &[], at("12:00")));
    let undone = [Undone { task: "todoist:a".into(), at: at("08:00") }];
    assert!(ledger.would_earn("todoist:a", at("12:00"), &undone, at("12:00")));
    undo(&mut ledger, "a", "08:00");
    assert!(ledger.would_earn("todoist:a", at("12:00"), &[], at("12:00")));
    finish(&mut ledger, "a", "12:00", 60);
    assert_eq!(stands(&mut ledger), (2, 2, 2, 0));
}

#[test]
fn a_voucher_torn_before_the_undoing_is_paid_back_by_the_next_one_earned() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "slip", "08:00", 30);
    ledger.redeem_many(1, at("08:01")).unwrap();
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
    assert!(ledger.would_earn("todoist:slip", at("21:00"), &[], at("22:40")));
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

fn rate(ledger: &mut Ledger, every: u32, moment: &str) {
    let change = Change::Source { id: "tasks".into(), on: true, every };
    ledger.request(change, at(moment));
}

#[test]
fn undoing_across_a_rate_change_counts_the_day_as_if_never_done() {
    // Each: minutes before and after the rate goes from 30 to 60.
    for (a, b) in [(10, 50), (30, 30), (45, 100), (20, 70)] {
        let mut without_a = fresh(24, true);
        rate(&mut without_a, 60, "08:30");
        finish(&mut without_a, "b", "09:00", b);
        let mut without_b = fresh(24, true);
        finish(&mut without_b, "a", "08:00", a);

        let both = || {
            let mut ledger = fresh(24, true);
            finish(&mut ledger, "a", "08:00", a);
            rate(&mut ledger, 60, "08:30");
            finish(&mut ledger, "b", "09:00", b);
            ledger
        };
        let mut ledger = both();
        undo(&mut ledger, "a", "08:00");
        assert_eq!(stands(&mut ledger), stands(&mut without_a), "{a} then {b}");
        undo(&mut ledger, "b", "09:00");
        assert_eq!(stands(&mut ledger), (0, 0, 0, 0), "{a} then {b}");

        let mut ledger = both();
        undo(&mut ledger, "b", "09:00");
        assert_eq!(stands(&mut ledger), stands(&mut without_b), "{a} then {b}");
        undo(&mut ledger, "a", "08:00");
        assert_eq!(stands(&mut ledger), (0, 0, 0, 0), "{a} then {b}");
        // Nothing was torn, so nothing is owed.
        finish(&mut ledger, "c", "10:00", 60);
        assert_eq!(ledger.bank(), 1);
    }
}

#[test]
fn a_voucher_a_later_task_earns_instead_moves_to_it_in_the_log() {
    let mut ledger = fresh(24, true);
    finish(&mut ledger, "a", "08:00", 20);
    finish(&mut ledger, "slip", "09:00", 15);
    finish(&mut ledger, "b", "10:00", 20);
    assert_eq!(stands(&mut ledger), (1, 1, 1, 25));
    undo(&mut ledger, "slip", "09:00");
    assert_eq!(stands(&mut ledger), (1, 1, 1, 10));
    assert_eq!(ledger.today(at("20:00")).log[0].at(), at("10:00"));
}

#[test]
fn undoing_takes_the_voucher_it_helped_earn_not_a_later_tasks() {
    let mut ledger = fresh(1, true);
    finish(&mut ledger, "x", "08:00", 30);
    finish(&mut ledger, "slip", "08:30", 20);
    finish(&mut ledger, "b", "08:40", 20); // lost to the full Bank
    ledger.redeem_many(1, at("09:00")).unwrap();
    finish(&mut ledger, "c", "10:00", 30);
    assert_eq!(ledger.bank(), 1);
    undo(&mut ledger, "slip", "08:30");
    assert_eq!(ledger.bank(), 1);
    assert_eq!(ledger.today(at("20:00")).earned, 2);
}

#[test]
fn undoing_still_finds_its_voucher_once_the_days_edge_or_the_source_changes() {
    let changes = [
        Change::Curfew { start: time(22, 0, 0, 0), end: time(7, 0, 0, 0) },
        Change::DeleteSource("tasks".into()),
    ];
    for change in changes {
        let mut ledger = fresh(1, true);
        finish(&mut ledger, "x", "06:10", 30);
        finish(&mut ledger, "slip", "06:20", 20);
        finish(&mut ledger, "b", "06:30", 20); // lost to the full Bank
        ledger.request(change, at("06:40"));
        undo(&mut ledger, "slip", "06:20");
        assert_eq!(ledger.bank(), 1);
        assert!(!ledger.save().contains(r#""kept": false"#));
    }
}

#[test]
fn undoing_a_second_tick_that_day_leaves_the_first_counted_and_unmarks_its_block() {
    let mut ledger = fresh(24, true);
    let block = |start: &str| Scheduled {
        task: "todoist:a".into(),
        start: at(start),
        minutes: 30,
    };
    let covers = (at("00:00"), at("23:59"));
    ledger.plan("todoist", &[block("08:00")], covers, at("07:00"));
    ledger.plan("todoist", &[block("09:00")], covers, at("08:30"));
    finish(&mut ledger, "a", "09:10", 30);
    finish(&mut ledger, "a", "09:11", 30);
    undo(&mut ledger, "a", "09:11");
    assert_eq!(ledger.bank(), 1);
    let done: Vec<_> = ledger.today(at("20:00")).planned.iter().map(|p| p.done_at).collect();
    assert_eq!(done, [None, Some(at("09:10"))]);
}

/// Many made-up Days: tasks done, undone, and done again while the rate
/// changes and Tasks goes on and off. Each must end as if the undone ones
/// had never been done.
#[test]
fn any_mix_of_undoing_ends_as_if_the_undone_tasks_were_never_done() {
    // A small random generator (xorshift), seeded so a failure repeats.
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut pick = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for round in 0..3000 {
        // A Bank of 2 fills up; there, which ones it kept can differ.
        let small = pick(2) == 0;
        let limit = if small { 2 } else { 1000 };
        let mut ledger = fresh(limit, true);
        enum Step {
            Task(String, String, u32),
            Rate(u32, bool, String),
        }
        let mut steps: Vec<Step> = Vec::new();
        for i in 0..8 {
            let moment = format!("08:{:02}", i * 2);
            let done: Vec<usize> = (0..steps.len())
                .filter(|&j| matches!(steps[j], Step::Task(..)))
                .collect();
            match pick(6) {
                0 => {
                    let (every, on) = ([20, 30, 60][pick(3) as usize], pick(4) > 0);
                    let change = Change::Source { id: "tasks".into(), on, every };
                    ledger.request(change, at(&moment));
                    steps.push(Step::Rate(every, on, moment));
                }
                1 | 2 if !done.is_empty() => {
                    let gone = done[pick(done.len() as u64) as usize];
                    if let Step::Task(task, moment, _) = steps.remove(gone) {
                        undo(&mut ledger, &task, &moment);
                    }
                }
                _ => {
                    let (task, minutes) = (format!("t{i}"), pick(10) as u32 * 10);
                    finish(&mut ledger, &task, &moment, minutes);
                    steps.push(Step::Task(task, moment, minutes));
                }
            }
        }
        let mut never = fresh(limit, true);
        for step in &steps {
            match step {
                Step::Task(task, moment, minutes) => finish(&mut never, task, moment, *minutes),
                Step::Rate(every, on, moment) => {
                    let change = Change::Source { id: "tasks".into(), on: *on, every: *every };
                    never.request(change, at(moment));
                }
            }
        }
        let (got, want) = (stands(&mut ledger), stands(&mut never));
        assert_eq!(got, want, "round {round}");
        // Which task each Voucher is logged under, and whether it was kept.
        let entries = |ledger: &mut Ledger| {
            let mut list: Vec<(String, bool)> = Vec::new();
            for e in ledger.today(at("20:00")).log {
                if let Entry::Earned { task, kept, .. } = e {
                    list.push((task, small || kept));
                }
            }
            list.sort();
            list
        };
        assert_eq!(entries(&mut ledger), entries(&mut never), "round {round}");
        // Nothing was torn, so the Bank holds exactly the kept ones.
        let log = ledger.today(at("20:00")).log;
        let kept = log.iter().filter(|e| matches!(e, Entry::Earned { kept: true, .. }));
        assert_eq!(ledger.bank() as usize, kept.count(), "round {round}");
    }
}

#[test]
fn a_voucher_lost_only_because_the_undone_one_filled_the_bank_is_kept_after_all() {
    for torn in [false, true] {
        let mut ledger = fresh(1, true);
        finish(&mut ledger, "slip", "08:00", 30);
        finish(&mut ledger, "b", "08:10", 30);
        if torn {
            ledger.redeem_many(1, at("08:15")).unwrap();
        }
        undo(&mut ledger, "slip", "08:00");
        assert_eq!(ledger.bank(), u32::from(!torn));
        // Nothing is owed either way: the Voucher torn was b's.
        if torn {
            finish(&mut ledger, "c", "10:00", 30);
            assert_eq!(ledger.bank(), 1);
        }
    }
}

#[test]
fn a_voucher_torn_between_two_others_is_still_owed() {
    let mut ledger = fresh(1, true);
    finish(&mut ledger, "slip", "08:00", 30);
    ledger.redeem_many(1, at("08:05")).unwrap();
    finish(&mut ledger, "b", "08:10", 30);
    finish(&mut ledger, "c", "08:20", 30); // lost to the full Bank
    undo(&mut ledger, "slip", "08:00");
    assert_eq!(ledger.bank(), 0);
}

#[test]
fn a_lost_voucher_that_moves_to_a_later_task_goes_in_the_bank_if_there_is_room() {
    let mut ledger = fresh(1, true);
    finish(&mut ledger, "x", "08:00", 30);
    finish(&mut ledger, "a", "08:10", 20);
    finish(&mut ledger, "slip", "08:20", 15); // lost to the full Bank
    ledger.redeem_many(1, at("08:30")).unwrap();
    finish(&mut ledger, "c", "08:40", 20);
    undo(&mut ledger, "slip", "08:20");
    assert_eq!(stands(&mut ledger).0, 1);
}
