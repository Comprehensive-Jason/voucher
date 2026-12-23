# Android blocks through Accessibility and guards only its own settings pages

Supersedes ADR 0003 and ADR 0007, and amends ADR 0004 on Android.

Voucher on Android no longer becomes Device Owner. Its Accessibility service does the blocking, as Freedom's does: when a blocked app comes to the front it opens Voucher's blocked screen over it (not home first, since a video app takes Home as leaving and plays on in picture-in-picture), and when Chrome or Brave shows a blocked site it presses Back and opens the same screen. To keep a few taps in Settings from undoing that, the service also guards Voucher's own settings pages, and only those: its App info (Force stop, Uninstall, Clear data), its Accessibility page, its device admin page, and the uninstall prompt send you home with a note that releasing the device waits for the Morning boundary. Voucher is also a plain device admin (no policies), so it can't be uninstalled from the home screen. Setup asks for four things: Accessibility, device admin, usage access, and leaving Voucher out of battery optimization.

Chosen on 2026-12-01, before the first real device, because Device Owner is too likely to leave problems that can't be undone: it blocks safe mode and factory reset from Settings, can't be lifted over ADB, and getting it means freezing every app that holds an account and rebooting.

## Considered Options

- **Device Owner (ADR 0003):** the strongest lock, but the hardest to recover from if Voucher misbehaves, and setting it up is the riskiest step on a daily phone.
- **Accessibility and device admin only, Freedom's level:** easiest to switch off, which at 23:00 is the bypass this project exists to stop.
- **This, plus all of Settings blocked during Curfew (Freedom's own advice):** the outright Settings block ADR 0003 rejected.

## Consequences

- **Safe mode is the way out.** It turns off every downloaded app, Voucher's Accessibility service included, so Voucher can be switched off and uninstalled from there. That is the escape Device Owner removed, and it is accepted: it takes a restart, and the Ledger sees it.
- **Switching blocking off is seen, not prevented.** The Enforcer checks in with the Ledger only while the Accessibility service is on (or the device is released), so time without it shows in the Log as a Gap, as stopping the Windows guard does.
- **The clock isn't locked any more.** Device Owner kept the date and time settings shut; now the Enforcer goes by a trusted clock instead: the Ledger's time from its replies' Date header, counted on with Android's since-boot timer, and never below the last time it gave. Winding the clock back can't stretch an Unlock or end Curfew early.
- **Guarding goes by the words on screen.** A page is Voucher's when it names Voucher and shows something only that page has (Force stop or Uninstall, "Deactivate this device admin app", the service's own description, "Stop Voucher?"), in English and in Settings' own strings for the phone's language. A Settings redesign or an unusual language can slip past it; the Apps and Accessibility lists, which name Voucher too, stay open on purpose.
- **Restricted settings.** Android 13 and later grey out the Accessibility switch of an app installed from a file until "Allow restricted settings" is chosen in its App info; Setup says so and links there. Installing with `adb install` avoids it.
- **One UI may stop the service in the background.** Leaving Voucher out of battery optimization makes that less likely; when it happens, blocking stops and the Ledger shows a Gap.
- **Sites:** blocked by reading the address bar of Chrome and Brave (ADR 0009's reader), not by browser policy, which needs Device Owner. Other browsers stay blocked as whole apps through "Other browsers" (ADR 0004), and in-app browsers are still not covered. Amended 2026-12-23: Google Search plays YouTube videos inside its own results page, which stays on google.com, so a blocked youtube.com didn't stop them. Google marks that player with an `sv` parameter in the address's fragment (`…/search?q=…#ip=1&sv=…`), so a Google search page carrying one counts as youtube.com, for blocking and for site time. Back closes the player and leaves the results. Embeds on other sites are still not covered, since only the address bar is read.
- **Guarding starts once Voucher has seen all four permissions on**, checked when you come back to its Setup or Protection screen, not when the Ledger's Setup is done: that can have happened on another device, and a new phone would then be sent home from its own Accessibility page the moment the switch went on (found on the emulator).
- **Releasing a device** stops the blocking and the guarding and removes the device admin, so Voucher can be switched off and uninstalled. A device made Device Owner before this gives it up on its own, lifting its suspensions first.
