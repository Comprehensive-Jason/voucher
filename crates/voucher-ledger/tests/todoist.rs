use jiff::Timestamp;
use voucher_ledger::{Completion, todoist};

const ACTIVITIES: &str = include_str!("fixtures/todoist-activities.json");

fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

#[test]
fn completed_tasks_outside_excluded_projects_become_completions() {
    let completions = todoist::completions(ACTIVITIES, &["LEISURE-PROJECT"]).unwrap();

    assert_eq!(
        completions,
        vec![
            Completion {
                task: "todoist:6XGgmFVcrG5RRjVr".into(),
                title: "Finish the problem set".into(),
                at: at("2026-10-06T16:30:00Z"),
                minutes: 0,
            },
            Completion {
                task: "todoist:6XGgmHabit00001".into(),
                title: "Stretch 10 min".into(),
                at: at("2026-10-06T18:00:00Z"),
                minutes: 0,
            },
        ]
    );
}

#[test]
fn a_task_scores_its_duration_in_minutes_and_nothing_without_one() {
    let task =
        |duration: &str| format!(r#"{{"id": "6X", "checked": true, "duration": {duration}}}"#);

    assert_eq!(
        todoist::minutes(&task(r#"{"amount": 45, "unit": "minute"}"#)).unwrap(),
        45
    );
    assert_eq!(todoist::minutes(&task("null")).unwrap(), 0);
    assert_eq!(todoist::minutes(r#"{"id": "6X"}"#).unwrap(), 0);
    // A whole-day duration isn't a day of work.
    assert_eq!(
        todoist::minutes(&task(r#"{"amount": 1, "unit": "day"}"#)).unwrap(),
        0
    );
}
