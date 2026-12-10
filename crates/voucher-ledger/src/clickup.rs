//! Reads ClickUp's filtered team tasks (`GET /api/v2/team/{team_id}/task` with
//! `include_closed=true`). Only tasks that are done and assigned to the user
//! count, so a teammate finishing their own work earns nothing here. Each
//! counts its tracked time when any was logged, or its estimate otherwise.
//!
//! Time blocks (see `planned`) are not read from ClickUp yet. A task has a
//! `start_date` and a `time_estimate` (both milliseconds), but the filtered
//! team tasks endpoint can't filter by start date (only due, created,
//! updated, and done dates), its reference doesn't list `start_date_time`
//! (whether the start has a time of day), and `time_estimate` arrives as a
//! number or a string. To add them: write a `scheduled(page, user_id)` here
//! returning `Scheduled` blocks prefixed `clickup:`, and have `poll_clickup`
//! in main.rs return them as `Found::blocks` with the span its request
//! covers; `Ledger::plan` does the rest.

use jiff::Timestamp;
use serde::Deserialize;

use crate::Completion;

#[derive(Deserialize)]
struct Page {
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
struct Task {
    id: String,
    name: String,
    /// Unix milliseconds as a string, or null while the task is not done.
    date_done: Option<String>,
    assignees: Vec<Assignee>,
    #[serde(default)]
    time_estimate: serde_json::Value,
    #[serde(default)]
    time_spent: serde_json::Value,
}

/// ClickUp durations are milliseconds, sent as a number or a string.
fn positive_ms(value: &serde_json::Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .filter(|&ms| ms > 0)
}

impl Task {
    fn minutes(&self) -> u32 {
        let ms = positive_ms(&self.time_spent)
            .or_else(|| positive_ms(&self.time_estimate))
            .unwrap_or(0);
        u32::try_from(ms.saturating_add(30_000) / 60_000).unwrap_or(u32::MAX)
    }
}

#[derive(Deserialize)]
struct Assignee {
    id: u64,
}

/// Turns one page of tasks into Completions for the tasks `user_id` is assigned to.
pub fn completions(page: &str, user_id: u64) -> Result<Vec<Completion>, serde_json::Error> {
    let page: Page = serde_json::from_str(page)?;
    Ok(page
        .tasks
        .into_iter()
        .filter(|task| task.assignees.iter().any(|a| a.id == user_id))
        .filter_map(|task| {
            let done_ms: i64 = task.date_done.as_ref()?.parse().ok()?;
            let minutes = task.minutes();
            Some(Completion {
                task: format!("clickup:{}", task.id),
                title: task.name,
                at: Timestamp::from_millisecond(done_ms).ok()?,
                minutes,
            })
        })
        .collect())
}
