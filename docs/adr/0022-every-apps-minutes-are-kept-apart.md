# Every app's minutes are kept apart from the Ledger's state

Android's Digital Wellbeing shows a Day's hours for one app at a time, never for all of them together, so an app that quietly takes too much time is hard to spot. Distraction time now has a second view, All apps, and the phone and tablet send the Ledger their minutes in every app to fill it.

They could have gone in with the Distraction minutes (`POST /usage`), but everything that reads those would then need to tell the two apart: goals, Insights, the days export, and Counterfoil all treat them as time in Distractions. There is also far more of it (30 or so apps a Day, each with 24 numbers), it changes every two minutes while a device is in use, and any change to `state.json` wakes every app waiting on `GET /status`.

So it has its own endpoint (`/apps`, by device and range of Days) and its own file, `apps.json`, beside `state.json`, kept as long as the log is. It is read and written only for those requests. If the file can't be read, only All apps goes without; blocking and Vouchers never depend on it, and the file is left as it was.

Apps are kept by package, since that is what a blocklist names. Which blocklist an app is on, or whether it is a Focused time app, isn't stored: the view works it out from the rules now, so an app blocked today takes its blocklist's color in earlier Days too.

## Consequences

- A device's first report includes the Days Android still has in detail (about ten), so the view doesn't start empty.
- Each phone, tablet, or PC opens on its own minutes and can switch to another device's, which is why each report says what its device is called and what kind it is. Devices are never added together. Windows reports from its foreground tally, which keeps only the current Day, so a Day's last numbers are lost if the Ledger can't be reached before 06:00.
- A website counts as its browser's time; Distraction time still counts blocked sites by domain.
- Anyone with the coach code can read it, as they can every other `GET`. Counterfoil doesn't ask for it.
- A Ledger older than this answers 404, and phones and tablets keep the Days to send until it is updated.
