# Plans earn by checking in

Finished tasks earn Vouchers and kept plans with people earned nothing, so when the two competed for an evening the plan lost. Plans is an Activity source for that time: the timed events on one chosen calendar earn their whole length once they end, at one Voucher per 30 minutes by default, as Tasks does.

Voucher's rule is that time is earned by work that can be checked, not granted on request, so a plan has to be shown to have happened. When a Plans event starts, the phone posts a "Check in?" notification. Tapping it opens a check-in that takes one location reading while it is in front, looks up the event's place with Android's geocoder, and checks in if the reading is within 200 m of the place, plus the reading's own accuracy. A reading rougher than 150 m, or one from a simulated location, doesn't count. A miss leaves the notification up, so it can be tried again while the plan runs.

The phone keeps its check-ins and, like Focused time, reports the Day's running total of minutes: every checked-in event that began in the Day and has ended. The total goes to `/report` from the one phone that chose the calendar, the only device that offers check-ins.

A check-in belongs to one occurrence at one place: the event, its start and end, and its place. A plan moved to another time or place needs a new check-in there. Once a plan's minutes are reported, the phone keeps them as counted, so editing or deleting the event later never shrinks the total (which would make the next plan pay nothing until it caught up). A plan counted on one Day never counts on another, and yesterday and today meet at the later of yesterday's own end and today's start. That edge comes from the Ledger's rules alone, so moving Curfew's end neither counts a plan twice nor loses one between the old and new edges, on one device or several. Only a reading taken while the plan runs, with the check-in screen up, counts. Two calendars with the same account and name can't be told apart, so neither can be chosen. Yesterday's total is sent all through today, as the Ledger accepts it. What a report counts is kept before it is sent, so a reply lost after the Ledger took it is sent again as the same total. A reading taken while the plan ran counts even if the place lookup answers after it ends. The check-in offer needs only the last rules the phone saw, not the Ledger, so a phone offline at the plan still offers it.

## Considered Options

- A calendar event pays with no check: cheap, but a plan skipped still pays unless its event is deleted.
- Watching location in the background with a geofence for each event: no tap needed, but it needs background location, the heaviest location permission, and it keeps a running record of where the phone has been.
- Places pinned by hand in Voucher, instead of the geocoder: nothing leaves the phone, but every new place needs pinning first. The geocoder sends the place's text (not the phone's position) to the phone's map service, which on most phones is Google's.

## Consequences

- One calendar, the source's one member, written `cal:<device>|<account>|<name>`: the device that chose it is the only one that offers check-ins and reports Plans. Choosing another, or choosing from another device, is a new member, so it waits for the Morning boundary like any other.
- One reporter, because the Day a plan counts on depends on Curfew's end, which can change between one device's report and another's. Four review rounds of cross-device fixes kept finding a new way for two devices to file the same plan on two Days; with one device, its own record of what it counted settles that.
- Only timed events with a place count: all-day, declined, and cancelled events, and events with no place (a video call), earn nothing.
- Location is read only while a check-in is open, never in the background. No place, title, or position reaches the Ledger: only minutes, as with every other source.
- An event made at the spot where the user already is would check in. The check is that a plan was where it said, not that it was planned ahead.
- The source ships switched off, with no calendar. A Ledger saved before this gets it once, switched off, and `plans` in its state records that it has, so deleting it later sticks.
- Only the phone that chose the calendar checks in. Leave it at home and the plan earns nothing.
- A timed plan longer than a Day can't check in: its Day would stop taking reports before it ended.
- A place the geocoder can't find, such as "Sam's", can't check in. A chain's name finds its top result, which may be another branch.
- A plan reported during Curfew with earning there switched off never pays, as for every source.
