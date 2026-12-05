# Android Focused time stops when nobody is there

Until now, Android counted Focused time for as long as a focus app was in front with the screen on. Leaving Anki open on a phone whose screen stays on, or on a tablet on a stand, kept earning with nobody there. Windows has had an away rule since ADR 0017: 3 minutes without input and the user is away.

Android now has the same rule. The Accessibility service (ADR 0012) also listens for taps, long presses, scrolls, and typing, in any app, and each one makes the next 3 minutes present. Opening an app counts as one too. A focus app's or site's time outside those stretches earns nothing. The service notes only that an input happened and when, never what was tapped or typed. Stretches go into Voucher's preferences, at most every 30 seconds, and are kept for two Days.

Window and content changes don't count as input, since apps make those by themselves: a review timer ticking, a video playing, a dialog opening.

On an emulator with AnkiDroid 2.25.3, Show answer and the answer buttons (both inside its card's web view) each counted as input.

## Considered Options

- **Screen on as presence (before):** cheap, but it doesn't catch an app left open on a screen that stays on.
- **UsageStats' user interaction events:** no Accessibility events needed, but Android rate-limits them and doesn't promise them for every app.
- **Joining overlapping time across devices in the Ledger:** catches Anki open on the PC and the phone at once, but it needs timelines from every device. With an away rule on both, only time spent alternating between them could still count twice.

## Consequences

- Focused time on Android can only go down. Reading one long card for over 3 minutes without touching the screen counts as away after those 3 minutes, as on Windows.
- Only Focused time follows the rule. Distraction minutes still count all the time in front with the screen on, so an Unlock isn't stretched by leaving a Distraction open.
- Time from before the service first noted input on a device counts in full, so the Day this arrives keeps what it had.
- Time while the service is off later counts only its first 3 minutes. Blocking is off then too, the Ledger shows the Gap, and the device doesn't report until the service is back.
- A scroll that an app makes by itself (a feed that scrolls on its own, say) counts as input. No focus source has such an app today.
