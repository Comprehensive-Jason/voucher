# Obsidian's web viewer tabs on blocked sites are closed by Voucher

Superseded by ADR 0027 (2026-12-30): a web viewer's page is covered, as in any other program, and its tab stays open.

Obsidian's Web viewer opens any website in a tab. Obsidian is built on Chromium but reads no browser policy, so the blocklist of [ADR 0004](0004-websites-blocked-by-browser-policy.md) never reached it: youtube.com played there while every browser blocked it.

Now, while Distractions are blocked, the Windows tray app reads Obsidian's windows through UI Automation every second. A web viewer's page gives its own address; when its site is on a blocklist (the most specific entry wins, so Allowed sites stay open), Voucher presses the Close button in that tab's header and shows the paused window. This needs neither the keyboard nor Obsidian in front, and covers split panes, stacked tabs, and windows of their own.

- **A pinned tab** has Unpin where Close would be, so it is unpinned, then closed a second later.
- **A tab in a sidebar** has neither, so Voucher opens the tab beside it. A sidebar with no other tab stays as it is, and only the paused window shows.
- **A video embedded in a note** stays: its page sits inside the editor, not directly in the tab, and closing it would close the note.

Being read makes Chromium do extra work on every change to a window, which could slow typing in a long note. Obsidian's own windows run without Chromium's sandbox and web pages run with it, so Voucher first looks at the arguments of Obsidian's processes, and reads its windows only while one of them is showing a web page.

Tried in a Windows 11 VM with Obsidian 1.15.1 (2026-12-28).

## Considered Options

- **An Obsidian plugin:** it would know every tab's address, but it has to be installed in each vault, and turning it off there takes one click.
- **Obsidian's command line:** it can list and close tabs, but it is off until switched on in Obsidian's settings, and starts a program for every look.
- **Closing Obsidian,** as a blocked web app's window is closed: notes are Tools, and Obsidian opens its last tabs again, so it would be closed again each time.

## Consequences

- It depends on the names Obsidian gives its tabs' parts, so an Obsidian update can break it until Voucher is fixed.
- The page can show for a second or so before its tab closes.
- A web viewer behind another tab isn't read, so it plays on until it is switched to, as in a browser (ADR 0004).
- Quitting Voucher's tray app stops it, as with web apps ([ADR 0021](0021-windows-web-apps-are-their-own-programs.md)).
- A closed tab doesn't come back after a tear; Obsidian's "Undo close tab" (Ctrl+Shift+T) opens it.
- Time in a web viewer still counts as Obsidian's, not the site's.
