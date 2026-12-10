use jiff::Timestamp;
use voucher_ledger::{Completion, clickup};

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
    use serde_json::json;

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
