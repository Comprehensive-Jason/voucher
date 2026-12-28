# Voucher

An app and website blocker in which free time is earned by verified productive work rather than granted on request. The name nods to the labour certificates of Marx's *Critique of the Gotha Programme*: proof of work done, cashed in later for an equal share.

## Language

### Authority and devices

**Ledger**:
The single authority that credits Vouchers, keeps the Bank, and signs Unlocks. There is exactly one.
_Avoid_: server, backend, verifier service

**Coach code**:
A second, narrower access code (`access.coach.code`) for an AI assistant or other helper: it reads everything, sets goals, adds and removes hand-written Markers, and moves the Daily goal, and the Ledger refuses it anything else.
_Avoid_: API key, read-only code

**Enforcer**:
A per-device program that blocks Distractions unless an Unlock is active. It can check an Unlock's signature but never create one.
_Avoid_: blocker, client, agent

### Apps

**Counterfoil**:
The companion app that reads the Ledger and shows how Days went beside sleep, calendars, goals, and Markers. It never Redeems, and of the rules it changes only the Daily goal; it writes Markers and goals (later, mood). A counterfoil is the stub kept as a record when a ticket is torn off. Voucher, the app, is the one that enforces (ADR 0010).
_Avoid_: viewer, dashboard app, observer

**Reporter**:
The one app that sends a given kind of data to the Ledger: Voucher's Android app for workouts, steps, sleep, calendars, plans kept, focus, and Distraction; Counterfoil for mood. No kind has two.
_Avoid_: source (that's an Activity source), uploader

**Insight**:
A finding from the history, with how sure it is where that applies: what goes with what across Days (more focus on Days after a long night), this week against the usual, where lost planned time falls, something that keeps happening, Before and after on a Marker, a lapse, or a goal's hit rate shifting or two goals going together or against each other. Shown, never acted on by itself; one may suggest an Experiment.
_Avoid_: correlation, tip, recommendation

**Experiment**:
A rule change made on purpose and tied to a Marker, so Before and after can say whether it worked: 3 Days settle, 14 are measured, and the verdict comes the Day after. One runs at a time, started only from Voucher.
_Avoid_: trial, test

### Earning

**Activity source**:
An external record of productive work that the Ledger reads, such as completed tasks, workouts, or Focused time in a chosen app.
_Avoid_: integration, verifier, provider

**Focused time**:
Time a chosen app, or a chosen site in a browser, spends in the foreground while the screen is on and the user is active. Time open in the background or on an idle screen does not count.
_Avoid_: screen time, usage, time open

**Showing up**:
The Activity source for time kept with other people: timed events with a place on its chosen calendars, each worth the time from its Check-in to its end, once it ends (ADR 0024). A Check-in by the start earns the whole event, and a late one only the time left. Events with no place earn nothing. Its kind and id in the code are `plans`, its name until 2026-12-23.
_Avoid_: Plans (in the UI), meetings, social time

**Busy time**:
The calendars chosen for Trends, and what they give each Day: its events and its busy stretches. Nothing earns from them; they are separate from Showing up's calendars.
_Avoid_: Calendars (as the card's name), calendar load

**Check-in**:
One location reading the phone takes when the user taps "Check in" on a Showing up event, from 10 minutes before it starts until it ends. It counts if the phone is within 200 m of the nearest match for the event's place, plus the reading's accuracy. Location is never read in the background.
_Avoid_: geofence, tracking, attendance

**Task minutes**:
What a finished task is worth when the Ledger first counts it. ClickUp uses the task’s tracked time, or its estimate if no time was logged. Todoist uses its planned duration. A task with neither tracked nor planned time counts zero. Each piece of work lives in one task manager, so nothing counts twice; a parent task and its subtasks each count their own. Undoing a finished Todoist task takes its minutes back, and any Voucher they earned.
_Avoid_: task count, estimate, time spent

**Web app**:
On Windows, a site installed as an app from Brave, Chrome, or Edge, such as Readwise Reader. It runs inside the browser's process, so Voucher knows it by the app id its browser gives it (ADR 0021). In a source or blocklist it is a member written `pwa:<id>`, under Apps. On Android an installed web app is an ordinary app.
_Avoid_: PWA (in the interface)

**Site**:
A website counted or blocked by its domain, which covers every subdomain (readwise.io covers read.readwise.io). Its time is read from the browser's address bar (ADR 0009). In a source it is a member written `site:readwise.io`; in a blocklist it sits under Sites.
_Avoid_: URL, page

**Earning rate**:
How many Vouchers one kind of activity is worth, such as one Voucher per 30 Task minutes of finished tasks or per 30 minutes of Focused time.
_Avoid_: exchange rate, multiplier

**Voucher**:
One earned, unredeemed unit of free time, held in the Bank until Redeemed. On screen it is drawn as a tear-off slip; tearing one off Redeems it.
_Avoid_: token, credit, point, ticket

**Bank**:
The Vouchers currently held. They carry over from day to day.
_Avoid_: balance, wallet

**Bank limit**:
The most Vouchers the Bank can hold. Vouchers earned while the Bank is full are forfeited.
_Avoid_: cap, max balance

**Day**:
The span from one Curfew's end to the next (06:00 to 06:00 by default), not the calendar day. Goals, the Streak, the Log, and "today" all use it.
_Avoid_: calendar day, date

**Daily goal**:
The number of Vouchers to earn in one Day for that Day to count toward the Streak. It motivates; it never changes access.
_Avoid_: target, quota

**Goal**:
A target for one measure the Ledger keeps (Vouchers, a source's Vouchers or Days, focus minutes, the longest focus stretch, Distraction, Unlocks, time asleep, bedtime, or wake-up), at least or at most, over a Day or a Monday-to-Sunday week. The Daily goal is the first goal, kept as its rule; the others only motivate, change nothing, and apply at once. Each has a hit rate: the share of known Days or weeks that met it. A health app's own goals aren't read; the user sets matching ones here (ADR 0013).
_Avoid_: habit, objective, KPI, synced goal

**Streak**:
The run of consecutive Days on which the Daily goal was met. Today joins it the moment its goal is met. Sick Days are skipped: they neither add to it nor end it.
_Avoid_: chain, combo

**Sick Day**:
A Day marked as sick, today or yesterday. The Streak skips it, only so many Vouchers can be Redeemed on it (6, unless Rules says otherwise), and statistics leave it out. It can't be undone until the Day is over (ADR 0025). It is kept apart from Markers, though the "Sick" Marker is how it is offered.
_Avoid_: rest day, day off, freeze, skip

### Spending

**Redeem**:
To spend one Voucher from the Bank to open one Unlock.
_Avoid_: spend, cash in, use
_On screen_: the app says "unlock" for this everywhere ("Unlocked 20 min · 2 Vouchers", "first unlock"); "tear" names only the gesture that does it ("Drag right to tear"). "Redeem" stays the word in code and here.

**Unlock**:
A signed window during which Distractions are allowed. Each Redemption adds one Unlock length; Redeeming during an Unlock extends it rather than starting a second one. When it ends, everything locks again.
_Avoid_: session, break, grant, token

**Unlock length**:
How many minutes one Unlock lasts.

**Pass**:
A short, signed window that opens one named Tool for a stated reason. It costs no Vouchers and never opens a Distraction.
_Avoid_: scoped pass, exception, override

### Targets

**Distraction**:
An app or site, such as social media or games, that is blocked unless an Unlock is active.
_Avoid_: blocked app, blacklist entry

**Blocklist**:
A named set of Distractions (apps, sites, or a maintained list such as the public Invidious instances) that can be switched on or off as one. Premade blocklists ship with Voucher and can be reset; the user's own are "Yours". A blocklist change is a Tightening when everything blocked before is still blocked after it.
_Avoid_: filter, group

**All apps**:
Distraction time's other view: one phone's or tablet's minutes in every app, not only Distractions, hour by hour. It is for finding apps worth blocking; it never counts toward Distraction time, a goal, or a Voucher (ADR 0022).
_Avoid_: screen time, Digital Wellbeing

**Allowed site**:
A domain a blocklist keeps open inside the sites it blocks, such as music.youtube.com inside youtube.com (the premade YouTube blocklist ships with it). The most specific site wins, so an Allowed site covers its own subdomains, and a site any blocklist blocks outright stays blocked. Allowing one is a Loosening; switching one off or removing it is a Tightening.
_Avoid_: whitelist entry, exception, carve-out

**Tool**:
An app or site, such as system settings or admin pages, that is never blocked by default.
_Avoid_: whitelist entry, exception

### Commitment

**Tightening**:
A rule change that reduces access. It takes effect immediately.

**Loosening**:
A rule change that increases access, including pausing, moving the Curfew, raising an Earning rate, the Bank limit, the sick Day limit, or the Unlock length, and removing an Enforcer's protections. It never takes effect immediately.
_Avoid_: unlock, edit

**Release**:
Letting one device's Enforcer stop enforcing so Voucher can be removed from it. Always a Loosening.
_Avoid_: uninstall, disable

**Morning boundary**:
The daily moment when every pending Loosening takes effect.
_Avoid_: cooldown, delay

**Curfew**:
The nightly window during which no Voucher can be Redeemed.
_Avoid_: bedtime block, sleep mode, downtime

**Gap**:
A stretch of time in which an Enforcer failed to check in with the Ledger, reported the next morning.
_Avoid_: outage, missed heartbeat

**Break-glass code**:
A single-use offline code that lifts all blocking when the Ledger is unreachable, and whose use is always reported.
_Avoid_: recovery code, master password
