# All apps counts one device at a time

All apps (ADR 0022) showed one device's minutes, with a button to switch to another's. That made you add up Obsidian on the phone and on the PC yourself, and simply adding the devices together would count an hour twice when a tablet plays a video beside a PC in use.

Now there is one list for all devices, and each moment counts on one of them:

- With an app in front on only one device, that device has it, however long ago it was touched. A video or a long page counts in full.
- With an app in front on two, the one touched last has it. If both are being touched, it's the one whose touches began last: it was just picked up.

Minutes per clock hour can't tell that apart, so a report (`POST /apps`) now also has a `timeline`: when each app was in front, and when the device was touched, in Unix seconds. On Android, touches are the inputs the Accessibility service already notes for Focused time (ADR 0018); on Windows, the time of the last input. Each counts for 30 seconds, so steady typing is one stretch. Opening an app counts as a touch, which is also all there is while the service is off.

The Ledger works the minutes out when it's asked for them (`GET /apps` without a `device`), since a device can report late and change what another one gets. It keeps exact times for 14 Days, longer than the 8 Days back a device sends. After that it writes each device's counted minutes over the reported ones and drops the times.

Windows stopped counting 3 minutes after the last input (ADR 0017), which left out a video watched on the PC. For All apps only, it now goes on counting while something keeps the display on, as browsers and video players do while a video plays. Focused time still needs input.

The same app has a different package on Android and on Windows. The app joins two with the same name into one row, and Block adds both to the blocklist. Two apps with one name on the same side, such as Google's Calendar and Samsung's, stay apart.

## Considered Options

- **Only the device with input in the last 3 minutes:** simple, but a video would stop counting after 3 minutes.
- **Splitting the clock hour by each device's share of it:** needs no timeline, but guesses, and a full hour on each would come out as half on each.

## Consequences

- Days from before this, and devices that haven't been updated, have only minutes. So does a Day whose times can't be right, such as after the clock was changed. Those are added up, and an hour that comes to more than 60 is scaled down to 60.
- A program that keeps the display on by itself, such as a keep-awake tool, makes whatever is in front on Windows count while nobody is there, until the PC locks or sleeps.
- Distraction time doesn't follow the rule: Distractions on two devices at once still count on both.
- Vouchers from before this can still ask for one device's minutes.
