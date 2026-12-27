# Tasks earn by planned minutes

Through 0.1.3, Tasks paid one Voucher per finished task (or per few tasks), whatever the task was. That rewarded splitting work into many small tasks and penalized weeks of fewer, heavier ones: a week of a few long tasks could hold the same planned time as a week of many short ones and earn a third less.

Now each finished task counts the minutes planned for it: its Todoist duration or its ClickUp time estimate. Tasks pays one Voucher per `every` planned minutes, 30 by default (as for the Focus sources), carrying the rest toward the next Voucher. A task with nothing planned counts 0, and so does a Todoist duration in whole days. A parent task and its subtasks each count their own minutes; each piece of work lives in one task manager, so nothing counts twice across them.

Todoist's activity log, which the Ledger reads because it lists every completion of a recurring task, doesn't carry durations. So the Ledger reads each newly finished task once (`GET /api/v1/tasks/{id}`) on the poll that first sees it, and only for completions that could still earn (`Ledger::would_earn`). A recurring task stays active after it is done, so its duration is read within one poll of being done; once counted, a completion is never read again, so editing the task later never rewrites a past score. If the read fails, the completion waits for the next poll rather than counting with nothing planned. ClickUp's task list already carries `time_estimate`.

A Ledger saved before this converts once on load: "one Voucher per N tasks" becomes "per N × 30 planned minutes", in its sources, any waiting rate change, and any part-way progress, and `task_minutes` in its state records that it has.

## Considered Options

- Keeping a task count with weights by label: needs retagging, and the durations already say how big a task is.
- Time actually spent (completion time minus the time block's start): Todoist records no time spent, and the signal is noisy when a task is started late or ticked off hours later. The overnight planner watches for durations drifting from real time instead.
- A shorter default, such as 25 planned minutes, closer to what a typical task paid before. 30 matches the Focus sources, so two Vouchers read as one hour everywhere. For a user whose tasks average under 30 planned minutes it pays less than before: a Tightening, so the switch needs no wait. One whose tasks average more earns more at once, which the upgrade allows as a one-time change of unit rather than a rule change.

## Consequences

- The Daily goal stays in Vouchers from every source, so its number doesn't change.
- A finished task now takes one Todoist request on top of each poll's activity read; Todoist allows 1,000 requests per 15 minutes.
- Durations are planned effort, not time worked, so the score is only as honest as the estimates. Shrinking an estimate to match a fast finish lowers its score.
- An older Ledger reading a newer state.json reads the minutes as tasks, which only makes Tasks slower to pay.
- The apps show Tasks like the other sources, as a bar toward the next Voucher in planned minutes, instead of a tally of task Vouchers.

## ClickUp tracked time

As of 2026-12-10, a finished ClickUp task counts the tracked time in `time_spent` when it is positive. Otherwise it counts its estimate. The Ledger selects the value when it first counts the checkoff and rounds it to the nearest minute. Later edits leave that checkoff’s credit in place. Todoist continues to use planned duration.

## Undone tasks

As of 2026-12-27, undoing a finished Todoist task takes back what it counted for. Todoist logs the undoing as its own `uncompleted` event, so the Ledger reads both kinds and pairs each undoing with the task's latest completion before it. If that completion had already counted, the Ledger counts its Day's tasks again without it, each at the rate it counted at, and takes back the Vouchers that no longer add up: out of the Bank, the Day's score, and the log. The task can then count again when it's really done, the same Day included.

A Voucher torn before the undoing can't be taken back from the Bank, so the next one earned repays it. Leaving the task counted instead would have made ticking, tearing, and unticking a free Unlock.

Each check reads the last three days of events, so a completion undone later than that, or counted before this existed, stays counted. ClickUp reports no undoing: a reopened task only stops being listed as done, so one that already counted stays counted.
