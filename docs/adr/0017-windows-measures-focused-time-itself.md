# Windows measures Focused time itself

Until 0.1.2, Focused time on Windows came from ActivityWatch: the app asked its local API every two minutes which programs had been in front while the user was not away. Without ActivityWatch running, the PC earned nothing from programs. ActivityWatch is a server plus three helper programs, each running all the time and taking memory, for a question Voucher already half answered: it sampled the program in front every 5 seconds to read browsers' address bars (ADR 0009).

Now that sampler records every program, not only browsers. Each sample gives its seconds to the program in front and, in a browser, to the site its address bar shows, so site time can never be more than its browser's time. Focused time, focus stretches, and the PC's Distraction minutes all read this one record, kept for the current Day and the one before in `sites.json` in the account's own folder (ADR 0015).

The user counts as present by ActivityWatch's rules, so the PC earns as it did before:

- Away after 3 minutes without keyboard or mouse input, and the time since the last input before going away doesn't count. Samples wait until the next input confirms them, so reports lag by up to 3 minutes.
- Away while the session is locked or the screen saver runs, which ActivityWatch doesn't check on Windows: input on the lock screen counts as input there.
- A Store app counts as its own program, not as `ApplicationFrameHost.exe`, its frame's host.

## Considered Options

- Keeping ActivityWatch: years of work behind it, but it must run separately on every PC, and Voucher earns nothing when it isn't running.
- Using ActivityWatch's code as a library: its Rust crates are only its server and client; the watchers that see windows and input are Python.
- A window event hook in place of 5-second sampling: switches are caught at once, but the hook needs a message loop on the sampler's thread, and the presence rules need regular samples anyway.

## Consequences

- Windows has one protection part, the guard. Setup, Protection, and the README no longer mention ActivityWatch, and ActivityWatch can be uninstalled.
- A Day already started under 0.1.2 keeps its higher totals in the Ledger, which keeps each device's highest, but its program stretches from before the update are replaced by the ones measured from then on.
- `sites.json` now holds the file name of every program used that Day. It never holds window titles or whole addresses, and it is the account's own file.
- Watching a video without touching anything still counts as away after 3 minutes, as with ActivityWatch.
- A browser that is a member of one source and a site that is a member of another both earn for the same minutes, as on the phone.
- This amends ADR 0008, which chose ActivityWatch, and ADR 0009, which sampled browsers only.
