//! Reads ClickUp's filtered team tasks (`GET /api/v2/team/{team_id}/task` with
//! `include_closed=true`). Only tasks that are done and assigned to the user
//! count, so a teammate finishing their own work earns nothing here. Each
//! counts its tracked time when any was logged, or its estimate otherwise.
//!
//! Also reads time blocks (see `planned`): open tasks with a start time and
//! a due time, as dragging one onto a ClickUp calendar sets, from the same
//! endpoint filtered by due date (it can't filter by start). A date with no
//! time of day comes back as 4 am in the time zone of whoever set it, with
//! nothing to say so (developer.clickup.com/docs/general-time), so 4 am is
//! taken as no time. Blocks in ClickUp's Planner are calendar events, which
//! its API doesn't have.

use jiff::{Timestamp, tz::TimeZone};
use serde::Deserialize;

use crate::{Completion, Scheduled};

/// The longest a task's start and due times can be apart and still be one
/// block of time, rather than the days it's open for.
pub const LONGEST_BLOCK_HOURS: i64 = 12;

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
    /// Unix milliseconds as a string, or null.
    #[serde(default)]
    start_date: Option<String>,
    #[serde(default)]
    due_date: Option<String>,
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

/// Turns one page of tasks into time blocks: the open ones `user_id` is
/// assigned to that run from a start time to a due time within
/// `LONGEST_BLOCK_HOURS`. `zone` is the Ledger's own.
pub fn scheduled(
    page: &str,
    user_id: u64,
    zone: &TimeZone,
) -> Result<Vec<Scheduled>, serde_json::Error> {
    let page: Page = serde_json::from_str(page)?;
    Ok(page
        .tasks
        .into_iter()
        .filter(|task| task.date_done.is_none())
        .filter(|task| task.assignees.iter().any(|a| a.id == user_id))
        .filter_map(|task| {
            let start = time_of(task.start_date.as_deref()?, zone)?;
            let due = time_of(task.due_date.as_deref()?, zone)?;
            let seconds = start.duration_until(due).as_secs();
            if seconds <= 0 || seconds > LONGEST_BLOCK_HOURS * 3600 {
                return None;
            }
            Some(Scheduled {
                task: format!("clickup:{}", task.id),
                start,
                minutes: u32::try_from((seconds + 30) / 60).ok()?,
            })
        })
        .collect())
}

/// A task's date as a moment, or None for one with no time of day.
fn time_of(ms: &str, zone: &TimeZone) -> Option<Timestamp> {
    let at = Timestamp::from_millisecond(ms.parse().ok()?).ok()?;
    let local = at.to_zoned(zone.clone()).time();
    (local != jiff::civil::time(4, 0, 0, 0)).then_some(at)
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
