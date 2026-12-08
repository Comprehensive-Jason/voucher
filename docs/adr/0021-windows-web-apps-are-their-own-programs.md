# Installed web apps on Windows are programs of their own

A site installed as an app from Brave, Chrome, or Edge (a PWA, such as Readwise Reader) runs in its own window but inside the browser's process. Windows' process list, which Voucher's app picker, sampler, and guard all read, sees only `brave.exe`, so a web app couldn't be added to a source or blocklist, its time counted as the browser's, and its window has no address bar for ADR 0009 to read.

Now each installed web app is a member of its own, `pwa:<id>`, where the id is the one Chromium gives the app (32 letters, a to p). Chromium uses the same id in two places Voucher can read without touching the browser's profile:

- **Its Start Menu shortcut** starts the browser with `--app-id=<id>`. Voucher finds installed web apps by reading the shortcuts in the Start Menu, and takes each app's name and icon from its shortcut. The app picker lists them after the running programs, and a shortcut picked with "Add a program from its file" adds its web app.
- **Each of its windows** has an AppUserModelID (the id Windows groups taskbar buttons by) of `<Browser>._crx_<id>`, with the browser profile after it when it isn't the first. The sampler reads it for the window in front; a web app's window counts as `pwa:<id>`, not the browser, and no site.

Read from Chromium's source (`GetAppUserModelIdForApp`, `GenerateApplicationNameFromAppId`, and the web-app shortcut code), not yet seen on a PC.

Blocking: the guard runs as a service outside the user's session and can't see windows, and closing the browser's process would close every tab. So the guard lists blocked web apps in its decision, and the tray app closes a blocked web app's window when it comes to the front, then shows the blocked window. After a tear, the app reopens it through its shortcut.

"Every game" is split at the same time (2026-12-07): `category:game`, now "Every game on mobile", is Android's games alone, and `category:launcher-game`, "Games in launchers", is the guard's game-folder rule on Windows. A Ledger with the old entry adds the new one beside it once, on or off as the old one was, so nothing blocked before goes unblocked.

## Considered Options

- **A web app counts as its site** (`site:readwise.io` covers its window too): one member for the tab and the app, and the browser's policy already blocks the site in both. Rejected for now: the app's address lives only in the browser profile's own database, which changes with browser versions.
- **Reading the window title:** a web app's title is its page's title, with nothing that names the app.

## Consequences

- A web app added to a source earns only on Windows; Android has no `pwa:` apps (an installed web app there is an ordinary package).
- A blocked web app is closed by the tray app, not the guard, so quitting Voucher's tray app lets it run, as it already lets a browser show a blocked site without the blocked window. The site itself stays blocked by browser policy when it is also on a blocklist.
- A web app's time no longer counts toward a source that has its browser as a member.
- Firefox installs no web apps on Windows. Other Chromium browsers (Vivaldi, Opera) likely name theirs the same way, but only Brave, Chrome, and Edge are named in the picker, and none was tried.
- Windows' guard now reads "Games in launchers", not "Every game". A guard updated before its Ledger, which still has only the old entry, would stop closing games in launcher folders until the Ledger updates, so the Ledger ships first.
- A web app installed in a browser profile and then removed keeps its member; it shows its kept icon and name until removed.
