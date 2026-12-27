use jiff::Timestamp;
use voucher_ledger::{Completion, Undone, todoist};

const ACTIVITIES: &str = include_str!("fixtures/todoist-activities.json");

fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

#[test]
fn completed_tasks_outside_excluded_projects_become_completions_unless_undone() {
    let events = todoist::events(ACTIVITIES).unwrap();
    let (completions, undone) = todoist::completions(events, &["LEISURE-PROJECT"]);

    assert_eq!(
        completions,
        vec![Completion {
            task: "todoist:6XGgmHabit00001".into(),
            title: "Stretch 10 min".into(),
            at: at("2026-10-06T18:00:00Z"),
            minutes: 0,
        }]
    );
    assert_eq!(
        undone,
        vec![Undone {
            task: "todoist:6XGgmFVcrG5RRjVr".into(),
            at: at("2026-10-06T16:30:00Z"),
        }]
    );
}

#[test]
fn undoing_takes_back_only_the_latest_completion_before_it() {
    let event = |kind: &str, moment: &str| {
        format!(
            r#"{{"object_type": "item", "object_id": "6X", "event_type": "{kind}",
                "event_date": "{moment}", "parent_project_id": null}}"#
        )
    };
    // Newest first, as Todoist sends them, and split over two pages.
    let pages = [
        [
            event("completed", "2026-10-07T16:00:02Z"),
            event("uncompleted", "2026-10-07T16:00:01Z"),
        ],
        [
            event("completed", "2026-10-07T16:00:00Z"),
            event("completed", "2026-10-06T16:00:00Z"),
        ],
    ];
    let events = pages
        .iter()
        .flat_map(|p| todoist::events(&format!(r#"{{"results": [{}]}}"#, p.join(","))).unwrap())
        .collect();
    let (completions, undone) = todoist::completions(events, &[]);

    let stands: Vec<Timestamp> = completions.iter().map(|c| c.at).collect();
    assert_eq!(stands, [at("2026-10-06T16:00:00Z"), at("2026-10-07T16:00:02Z")]);
    assert_eq!(undone.len(), 1);
    assert_eq!(undone[0].at, at("2026-10-07T16:00:00Z"));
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
