//! Reads Todoist's activity log (`GET /api/v1/activities`). The log records
//! each completion as its own event, including every completion of a recurring
//! task, which the completed-tasks endpoint does not reliably do. Undoing one
//! is an event too (`uncompleted`), and it takes the completion back.
//!
//! The log doesn't say how long a task was planned for, so the Ledger reads
//! each newly finished task once (`GET /api/v1/tasks/{id}`, which also
//! answers for a finished one) for its duration: see `minutes`. A recurring
//! task stays active with its next date, so its duration is read within a
//! poll of being done, and once counted is never read again; editing it
//! later never rewrites a past score.
//!
//! Also reads time blocks: active tasks with a due time and a duration
//! (`GET /api/v1/tasks/filter`). Fields relied on, from the API v1 reference
//! (developer.todoist.com/api/v1, the task object and "Due dates"): `id`,
//! `project_id`, `checked`, `is_deleted`, `due.date` (with a time part for a
//! timed task; ends in `Z` when the zone is fixed), and `duration.amount`
//! with `duration.unit` (`minute` or `day`). Titles are never read.

use jiff::Timestamp;
use serde::Deserialize;

use crate::{Completion, Scheduled, Undone};

#[derive(Deserialize)]
struct Page {
    results: Vec<Event>,
}

/// One event of the activity log.
#[derive(Deserialize)]
pub struct Event {
    object_type: String,
    object_id: String,
    event_type: String,
    event_date: Timestamp,
    parent_project_id: Option<String>,
    #[serde(default)]
    extra_data: ExtraData,
}

#[derive(Deserialize, Default)]
struct ExtraData {
    #[serde(default)]
    content: String,
}

/// The events on one page of the activity log.
pub fn events(page: &str) -> Result<Vec<Event>, serde_json::Error> {
    Ok(serde_json::from_str::<Page>(page)?.results)
}

/// Sorts activity events, from every page together and in any order, into
/// the Completions that stand and the ones since undone. Undoing a task
/// takes back its latest completion before that. Skips anything that isn't a
/// task being completed or undone, and completions in `excluded_projects`
/// (such as Leisure). The Completions' `minutes` are 0 until filled in from
/// `minutes`.
pub fn completions(
    mut events: Vec<Event>,
    excluded_projects: &[&str],
) -> (Vec<Completion>, Vec<Undone>) {
    events.retain(|event| event.object_type == "item");
    // At the same moment, the completion comes before its undoing.
    events.sort_by_key(|event| (event.event_date, event.event_type == "uncompleted"));
    let mut standing: Vec<Event> = Vec::new();
    let mut undone = Vec::new();
    for event in events {
        match event.event_type.as_str() {
            "completed" => standing.push(event),
            "uncompleted" => {
                let last = standing.iter().rposition(|e| e.object_id == event.object_id);
                if let Some(last) = last {
                    let taken = standing.remove(last);
                    undone.push(Undone {
                        task: format!("todoist:{}", taken.object_id),
                        at: taken.event_date,
                    });
                }
            }
            _ => {}
        }
    }
    let completions = standing
        .into_iter()
        .filter(|event| {
            !event
                .parent_project_id
                .as_deref()
                .is_some_and(|project| excluded_projects.contains(&project))
        })
        .map(|event| Completion {
            task: format!("todoist:{}", event.object_id),
            title: event.extra_data.content,
            at: event.event_date,
            minutes: 0,
        })
        .collect();
    (completions, undone)
}

/// One page of active tasks (`GET /api/v1/tasks/filter`, whose `results` are
/// task objects), for their time blocks.
#[derive(Deserialize)]
struct TaskPage {
    results: Vec<Task>,
}

/// The parts of a task a time block needs. Its title (`content`) is never
/// read: blocks keep no titles.
#[derive(Deserialize)]
struct Task {
    id: String,
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    checked: bool,
    #[serde(default)]
    is_deleted: bool,
    due: Option<Due>,
    duration: Option<Duration>,
}

#[derive(Deserialize)]
struct Due {
    /// `YYYY-MM-DD` for a full Day (no block), `YYYY-MM-DDTHH:MM:SS` for a
    /// floating time in the user's zone, or `…Z` (UTC) for a fixed zone.
    date: String,
    /// The older REST API's name for a due time; read if it is there.
    #[serde(default)]
    datetime: Option<String>,
}

#[derive(Deserialize)]
struct Duration {
    amount: u32,
    /// `minute` or `day`.
    unit: String,
}

/// Turns one page of tasks into time blocks: tasks with a due time (not a
/// full Day) and a duration in minutes, outside `excluded_projects`. A
/// floating due time is read in `zone`, the Ledger's own.
pub fn scheduled(
    page: &str,
    excluded_projects: &[&str],
    zone: &jiff::tz::TimeZone,
) -> Result<Vec<Scheduled>, serde_json::Error> {
    let page: TaskPage = serde_json::from_str(page)?;
    Ok(page
        .results
        .into_iter()
        .filter(|t| !t.checked && !t.is_deleted)
        .filter(|t| {
            !t.project_id
                .as_deref()
                .is_some_and(|project| excluded_projects.contains(&project))
        })
        .filter_map(|t| {
            let duration = t.duration?;
            if duration.unit != "minute" {
                return None;
            }
            let due = t.due?;
            let start = start_of(due.datetime.as_deref().unwrap_or(&due.date), zone)?;
            Some(Scheduled {
                task: format!("todoist:{}", t.id),
                start,
                minutes: duration.amount,
            })
        })
        .collect())
}

/// When a due date with a time starts: an instant as written (fixed zone),
/// or a floating local time in `zone`. None for a date with no time.
fn start_of(due: &str, zone: &jiff::tz::TimeZone) -> Option<Timestamp> {
    if !due.contains('T') {
        return None;
    }
    if let Ok(at) = due.parse::<Timestamp>() {
        return Some(at);
    }
    let local: jiff::civil::DateTime = due.parse().ok()?;
    local.to_zoned(zone.clone()).ok().map(|z| z.timestamp())
}

/// A task object (`GET /api/v1/tasks/{id}`), for its planned minutes.
#[derive(Deserialize)]
struct Planned {
    duration: Option<Duration>,
}

/// The minutes one task (a task object, as JSON) was planned for: its
/// duration in minutes, or 0 with none. A duration in whole days (which
/// Todoist's apps don't even show) also counts 0, as it does for time
/// blocks: a day-long task isn't 1,440 minutes of work.
pub fn minutes(task: &str) -> Result<u32, serde_json::Error> {
    let task: Planned = serde_json::from_str(task)?;
    Ok(task
        .duration
        .filter(|d| d.unit == "minute")
        .map_or(0, |d| d.amount))
}
