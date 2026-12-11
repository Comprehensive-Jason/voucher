use jiff::{Timestamp, tz::TimeZone};
use serde_json::json;
use voucher_ledger::{Completion, Scheduled, clickup};

const TASKS: &str = include_str!("fixtures/clickup-tasks.json");
const ME: u64 = 111;

fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

#[test]
fn only_done_tasks_assigned_to_me_become_completions() {
    let completions = clickup::completions(TASKS, ME).unwrap();

    assert_eq!(
        completions,
        vec![
            Completion {
                task: "clickup:86b1done".into(),
                title: "Draft the budget".into(),
                at: at("2026-10-07T04:00:00Z"),
                minutes: 90,
            },
            Completion {
                task: "clickup:86b4both".into(),
                title: "Return the library books".into(),
                at: at("2026-10-07T06:00:00Z"),
                minutes: 0,
            },
        ]
    );
}

#[test]
fn a_time_estimate_sent_as_a_string_still_scores() {
    let page = r#"{"tasks": [{"id": "s", "name": "S", "date_done": "1791345600000",
        "time_estimate": "1800000", "assignees": [{"id": 111}]}]}"#;
    assert_eq!(clickup::completions(page, ME).unwrap()[0].minutes, 30);
}

#[test]
fn tracked_time_overrides_the_estimate_before_rounding() {
    for (spent, estimate, expected) in [
        (json!(900_000), json!(1_800_000), 15),
        (json!("2730000"), json!(1_800_000), 46),
        (json!(60_000), json!(null), 1),
        (json!(1_000), json!(1_800_000), 0),
        (json!(0), json!(1_800_000), 30),
        (json!(null), json!(1_800_000), 30),
        (json!("invalid"), json!(1_800_000), 30),
    ] {
        let page = json!({"tasks": [{
            "id": "a", "name": "A", "date_done": "1791345600000", "assignees": [{"id": ME}],
            "time_spent": spent, "time_estimate": estimate,
        }]});
        assert_eq!(
            clickup::completions(&page.to_string(), ME).unwrap()[0].minutes,
            expected
        );
    }
}

/// What a task with these dates, set in Los Angeles, gives: its start and minutes.
fn block_of(start: Option<&str>, due: Option<&str>) -> Option<(Timestamp, u32)> {
    let ms = |t: Option<&str>| t.map(|t| at(t).as_millisecond().to_string());
    let page = json!({"tasks": [{
        "id": "a", "name": "A", "date_done": null, "assignees": [{"id": ME}],
        "start_date": ms(start), "due_date": ms(due), "time_estimate": 5_400_000,
    }]});
    let zone = TimeZone::get("America/Los_Angeles").unwrap();
    let found = clickup::scheduled(&page.to_string(), ME, &zone).unwrap();
    found.first().map(|b| (b.start, b.minutes))
}

#[test]
fn a_task_with_a_start_and_a_due_time_is_a_time_block() {
    let (start, due) = ("2026-12-11T13:00-08:00", "2026-12-11T14:30-08:00");
    assert_eq!(block_of(Some(start), Some(due)), Some((at(start), 90)));
    // Past midnight too.
    let (start, due) = ("2026-12-11T23:00-08:00", "2026-12-12T01:00-08:00");
    assert_eq!(block_of(Some(start), Some(due)), Some((at(start), 120)));
}

#[test]
fn a_task_without_both_times_or_open_for_days_is_not_a_time_block() {
    let (date, noon) = ("2026-12-11T04:00-08:00", "2026-12-11T12:00-08:00");
    for (start, due) in [
        (None, None),
        (None, Some(noon)),
        (Some(noon), None),
        // Dates alone: the same one, one of the two, and days apart.
        (Some(date), Some(date)),
        (Some(date), Some(noon)),
        (Some("2026-12-10T20:00-08:00"), Some(date)),
        (Some(date), Some("2026-12-15T04:00-08:00")),
        // Dates alone, set three time zones away.
        (
            Some("2026-12-11T01:00-08:00"),
            Some("2026-12-11T01:00-08:00"),
        ),
        (
            Some("2026-12-07T01:00-08:00"),
            Some("2026-12-11T01:00-08:00"),
        ),
        // Times days apart, and the wrong way around.
        (Some(noon), Some("2026-12-12T09:00-08:00")),
        (Some("2026-12-11T13:00-08:00"), Some(noon)),
    ] {
        assert_eq!(block_of(start, due), None, "{start:?} to {due:?}");
    }
}

#[test]
fn only_my_open_tasks_are_time_blocks() {
    let start = at("2026-12-11T13:00-08:00");
    let task = |id: &str, who: u64, done: Option<&str>| {
        json!({"id": id, "name": "A title", "date_done": done, "assignees": [{"id": who}],
            "start_date": start.as_millisecond().to_string(),
            "due_date": (start.as_millisecond() + 3_600_000).to_string()})
    };
    let page = json!({"tasks": [
        task("mine", ME, None), task("theirs", 222, None), task("done", ME, Some("1797024000000")),
    ]});
    let zone = TimeZone::get("America/Los_Angeles").unwrap();
    assert_eq!(
        clickup::scheduled(&page.to_string(), ME, &zone).unwrap(),
        [Scheduled {
            task: "clickup:mine".into(),
            start,
            minutes: 60
        }]
    );
}
