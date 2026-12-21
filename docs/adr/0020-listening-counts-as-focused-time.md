# Listening counts as Focused time

Since ADR 0018, Android counted Focused time only while a focus app was in front with the screen on and someone was touching it. A book read aloud by a reader app (Moon+ Reader's read-aloud, say) with the screen off, or with Maps in front on a walk, earned nothing, though it is the same reading.

Now that time counts too, under one rule: only one thing earns at a time. Listening to a focus app counts while:

- one of the source's apps runs a foreground service, as Android logs in its usage history (the way an app keeps playing with the screen off),
- the phone is playing sound on the music stream, which media and read-aloud use (the Accessibility service notes when, never what or from which app), and
- nothing else is in front with the screen on: no other focus app or site, and no Distraction.

It also stops at Curfew, so a book left playing overnight earns nothing.

Listening merges with the source's own time in front: Moon+ open on screen while it reads aloud counts once, and keeps counting after the 3 minutes without a tap that would otherwise make it away.

Moon+ Reader 10.8 runs read-aloud in a foreground service of type `mediaPlayback` (`BookTtsService`). It never sets a playback state on its media session, which it opens only for headset buttons, so the media session couldn't tell playing from paused. Its free version's read-aloud needs Pro, which an emulator without Google Play can't try, so this was read from its manifest and code, not seen running.

## Considered Options

- **A Listening source at a slower rate** (1 Voucher per 60 minutes, with a daily cap): counts listening while multitasking at half value, but adds a row to Today and Rules, another rate to tune, and still counts some minutes twice.
- **Counting all playback, concurrently:** simplest, but a game played over an audiobook would earn as Focused time while it spent as a Distraction.
- **The media session's playback state, through notification access:** needs another special permission, and Moon+ doesn't report a state.

## Consequences

- Focused time on Android can only go up. Listening while a game or a Distraction is in front earns nothing, and neither does listening while another focus app is in front.
- Any focus app that plays in the background counts, not only Moon+: an audiobook or podcast app added as a focus source works the same.
- When services overlap, only the source whose service started most recently earns for listening. If they started together, the lowest source id wins.
- Sound from another app (music, say) while a focus app's service happens to run counts as listening. A paused reader whose service keeps running needs sound from somewhere else to count, so this is rare.
- Time before Curfew that a reader plays to a sleeping listener still counts. Samsung Health's sleep could trim it, but it arrives hours later.
- Windows is unchanged: background audio there doesn't count.
