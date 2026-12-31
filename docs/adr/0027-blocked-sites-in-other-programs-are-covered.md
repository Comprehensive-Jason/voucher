# Blocked sites inside other programs are covered and muted

Supersedes ADR 0026.

Many Windows programs are built on Chromium and can show any website: T3 Code has a browser panel, and others open links in windows of their own. None read browser policy, so the blocklist of [ADR 0004](0004-websites-blocked-by-browser-policy.md) never reached them. [ADR 0026](0026-obsidian-web-viewers-are-closed-by-voucher.md) solved this for Obsidian alone, by pressing its Close button, and each program would have needed its own.

Now, while Distractions are blocked, the Windows tray app looks through the windows of every program built on Chromium each second, through UI Automation, which gives each page's address and its place on the screen. Over a page on a blocked site (the most specific entry wins, so Allowed sites stay open) it lays a panel saying "youtube.com is paused"; a click on it opens the blocked window. The panel follows the window and stays just above it, so other windows still cover both, and the rest of the program stays usable. It never takes the keyboard, and nothing pops up by itself, since the panel already explains.

- **Sound:** the program is muted while a page of it is covered, or a video would play on as a podcast. Windows remembers a program's mute after it closes, so Voucher notes each one in `muted.json` before muting it, and unmutes it when the page is gone, when Voucher closes, or when it next starts. It mutes nothing it can't note, and leaves an output alone while Windows can't list every sound on it. The uninstaller removes the note and waits before it closes Voucher, which takes that as the sign to unmute. Each of a program's sounds is noted on its own, so one muted by hand is left alone.
- **Players:** a video player made to be embedded stays, as in ADR 0026: YouTube's, Twitch's, and Vimeo's, each known by its address. Others are covered.
- **Left out:** Brave, Chrome, Edge, and Firefox, which have their policy.
- **Chromium:** plain Chromium, and browsers that keep its file name (ungoogled-chromium, Helium), are `chrome.exe` too but don't read Chrome's policy, so they are covered. Google Chrome is told apart by its folder, `Google\Chrome`. In the time charts, they still count as Chrome.
- **Obsidian** was closed by ADR 0026 until 2026-12-30. Covered, its tab comes back after a tear, sidebars and pinned tabs need nothing special, and an Obsidian update that renames a tab's parts can't break it.

Being read makes Chromium do extra work on every change, so a program is read only while it has more than one page process: its own interface takes one, and a website gets another. Chromium is always read, since its interface takes none. In T3 Code with 3,000 lines on screen, typing took a median of 15.6 ms a key with and without it, and the slowest key went from about 17 to 33 ms.

Tried in a Windows 11 VM with T3 Code 0.1.18, VS Code 1.151 (its own browser), and Vivaldi 8.3, a whole browser that is otherwise closed as one of the Other browsers (2026-12-30).

## Considered Options

- **Blocking the sites in Windows' DNS** (a Name Resolution Policy rule on the PC, with browsers using their own encrypted DNS): it worked, and covers every program at once, but it can't tell programs apart, so yt-dlp and other command-line tools lost the sites too.
- **A network filter for each program:** it sees addresses, not names, and YouTube shares its addresses with the rest of Google. An installed web app is also the browser's own process.
- **Pressing each program's own Close button,** as in Obsidian: it needs code for every program, and breaks when one changes.

## Consequences

- A new page can show for a second or so before it is covered, and the panel lags behind a window being resized: up to half a second, or a few on a busy PC, while the program lays itself out again.
- The page keeps running underneath, and an agent using it is not stopped.
- The program's own sounds are muted too while a page is covered.
- A menu the program opens over the page is under the panel.
- Quitting Voucher's tray app stops it, as with web apps ([ADR 0021](0021-windows-web-apps-are-their-own-programs.md)).
- Programs that show pages in another way (WebView2, Firefox's engine) are missed, and so is one whose only window is the site itself, unless it is Chromium; that program can be added to a blocklist.
- Time on the page still counts as the program's, not the site's, except in Chromium, whose address bar is read as Chrome's is.
