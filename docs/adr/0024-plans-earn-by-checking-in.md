# Plans earn by checking in

Finished tasks earn Vouchers and kept plans with people earned nothing, so when the two competed for an evening the plan lost. Plans is an Activity source for that time: the timed events on its chosen calendars earn the time from the check-in to their end, once they end, at one Voucher per 30 minutes by default, as Tasks does.

Voucher's rule is that time is earned by work that can be checked, not granted on request, so a plan has to be shown to have happened. Ten minutes before a Plans event starts, the phone posts a "Check in by 18:30" notification, naming its start. Tapping it opens a check-in that takes one location reading while it is in front, looks up the event's place with Android's geocoder, and checks in if the reading is within 200 m of the place, plus the reading's own accuracy. A reading rougher than 150 m, or one from a simulated location, doesn't count. A miss leaves the notification up, so it can be tried again until the plan ends.

A check-in by the start pays the whole plan. A later one pays only from the minute it was made to the end, with no grace period (Jason, 2026-12-25). Until then any check-in paid the whole plan, so arriving for the last five minutes of an evening earned all of it, and being late cost nothing. The offer comes early so that being on time is always possible.

Each kept plan is reported on its own. Once a checked-in plan ends, the phone sends it to `POST /plan` with its start, its end, when it was checked in to, and an id made of those and a hash of its place, which is the same on every device that has the event. The Ledger counts the plan on the Day it began, by the Ledger's own rules at the time, and pays each id's minutes once, ever. If two devices checked in, the earliest counts, whichever reports first: an earlier check-in adds the minutes the later one missed. So a lost reply can be sent again, the phone and the tablet can both check in, and a moved Curfew end can't pay a plan twice or swallow one. The Ledger keeps paid ids for a week; only today's and yesterday's plans pay, so an older one sent again is refused anyway. A running total for Plans through `/report`, as other sources send, is refused.

The first design reported a running Day total like Focused time, with no device key. Five review rounds kept finding ways for it to pay a plan twice or not at all, because each device decided which Day a plan belonged to, and a moved Curfew end, a second device, or a lost reply could make two of those decisions disagree. A list of paid plans in the Ledger removes the decision from the devices.

A check-in belongs to one occurrence at one place: the event, its start and end, and its place. A plan moved to another time or place needs a new check-in there. Only a reading taken from ten minutes before the plan starts until it ends, with the check-in screen up, counts, and never one taken before the tap. The place's name is looked up within 25 km of the reading and the nearest match is measured, so a chain's name finds the branch the phone is at. The search area is centred on the reading rounded to a tenth of a degree (about 11 km), so the map service learns the rough area but never the position. Two calendars with the same account and name can't be told apart, so neither can be chosen. The check-in offer needs only the last rules the phone saw, not the Ledger, so a phone offline at the plan still offers it.

## Considered Options

- A grace period of 10 to 15 minutes for a late check-in: kinder to a forgotten tap, but it makes habitual lateness free, which is the habit this should cost.
- A calendar event pays with no check: cheap, but a plan skipped still pays unless its event is deleted.
- Watching location in the background with a geofence for each event: no tap needed, but it needs background location, the heaviest location permission, and it keeps a running record of where the phone has been.
- Places pinned by hand in Voucher, instead of the geocoder: nothing leaves the phone, but every new place needs pinning first. The geocoder sends the place's text and the search area to the phone's map service, which on most phones is Google's.

## Consequences

- One or more calendars, each a member of the source, written `cal:<account>|<name>`. Adding one waits for the Morning boundary like any other member; taking one out applies now. An event on two chosen calendars (an invite copied to both) has one id, so it is offered and paid once. (Until 2026-12-22 the source took one calendar.)
- The source is shown as Showing up since 2026-12-23, named for what it rewards, so it reads apart from the Busy time card of calendars for Trends. Its kind and id stay `plans`; a Ledger whose source was still called "Plans" is renamed once, and a name the user chose stays.
- Only timed events with a place count: all-day, declined, and cancelled events, and events with no place (a video call), earn nothing.
- Location is read only while a check-in is open, never in the background. No place, title, or position reaches the Ledger: only each plan's start, end, check-in time, and id, whose place part is a hash.
- An event made at the spot where the user already is would check in. The check is that a plan was where it said, not that it was planned ahead.
- The source ships switched off, with no calendar. A Ledger saved before this gets it once, switched off, and `plans` in its state records that it has, so deleting it later sticks.
- A timed plan longer than a Day can't check in: its Day would stop taking reports before it ended.
- A place the geocoder can't find near the phone, such as "Sam's", can't check in. A vague name, such as "cafe", matches whichever one the phone is near.
- A plan reported during Curfew with earning there switched off never pays, as for every source.
