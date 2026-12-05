//! Reads ClickUp's filtered team tasks (`GET /api/v2/team/{team_id}/task` with
//! `include_closed=true`). Only tasks that are done and assigned to the user
//! count, so a teammate finishing their own work earns nothing here. Each
//! scores its `time_estimate` (milliseconds, as a number or a string; null or
//! missing when none was set) in minutes, as a Todoist task scores its
//! duration.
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
    time_estimate: Option<Estimate>,
}

/// A time estimate in milliseconds, which ClickUp sends as a number or a string.
#[derive(Deserialize)]
#[serde(untagged)]
enum Estimate {
    Number(u64),
    Text(String),
}

impl Estimate {
    /// To the nearest minute; 0 when it can't be read.
    fn minutes(&self) -> u32 {
        let ms = match self {
            Estimate::Number(ms) => *ms,
            Estimate::Text(ms) => ms.trim().parse().unwrap_or(0),
        };
        u32::try_from((ms + 30_000) / 60_000).unwrap_or(u32::MAX)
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
            let done_ms: i64 = task.date_done?.parse().ok()?;
            Some(Completion {
                task: format!("clickup:{}", task.id),
                title: task.name,
                at: Timestamp::from_millisecond(done_ms).ok()?,
                minutes: task.time_estimate.as_ref().map_or(0, Estimate::minutes),
            })
        })
        .collect())
}
