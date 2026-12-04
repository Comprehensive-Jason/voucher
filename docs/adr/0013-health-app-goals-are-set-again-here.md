# A health app's goals are set again here, not read

Sleep targets and step goals often live in a health app already, such as Samsung Health or Google Fit. Voucher and Counterfoil don't read them. Someone who wants a sleep target counted sets the same bedtime, wake-up, or time asleep goal in Counterfoil, and the goal sheet says so on those three measures. A step goal has no matching measure here, since steps count as Vouchers, so the note doesn't show for it. This replaces ADR 0011, which read Samsung Health's goals on the phone and kept them on the Ledger read-only.

## Considered Options

- **Keep reading Samsung Health's goals (ADR 0011):** rejected. Samsung's Health Data SDK license allows it only on the developer's own devices for development and testing, and forbids redistributing it, so the public APKs could never include it. Without Samsung's partner approval the SDK also reads only in Samsung Health's developer mode, which Samsung says isn't for users. It covered one health app, and of its six goals only bedtime and wake-up had a measure to count them.
- **Read them through Health Connect:** impossible. Health Connect has no goal records (checked 2026-12-02 against its data types list: the nearest, `PlannedExerciseSessionRecord`, is a workout plan, not a daily target).
- **Apply for Samsung's partnership:** rejected for now. It is a review of a one-person app with no promise of approval, for a feature that saves setting two numbers once.

## Consequences

- Two values can drift: a goal changed in the health app isn't changed here. Sleep targets rarely change, and the note in the goal sheet asks for the same target in both places.
- The Ledger keeps only the user's own goals. `POST /goals/external`, `owner`, `tracked`, and `goal_reporters` are gone. A `state.json` that still has `external_goals` loads without it, and the next save drops it.
- The Android app has no Samsung SDK hookup, no `src/samsung` or `src/nosamsung` source sets, and no Samsung Health goals switch, so every build, public or not, is the same app.
