# Websites are blocked by browser policy, not DNS, VPN, or extension

Amended by ADR 0012 (2026-12-01): on Android, where Voucher is no longer Device Owner, sites are blocked by reading Chrome's and Brave's address bar instead of managed configuration. Windows is unchanged.

Amended 2026-12-09: a blocklist can hold Allowed sites, kept open inside the sites it blocks (music.youtube.com inside youtube.com). The Ledger sends them as `allowed_sites`; Windows writes them to Chromium's `URLAllowlist`, where the more specific entry wins, and to Firefox's `WebsiteFilter` exceptions; Android and the tray app pick the most specific entry covering the address bar's host. A site also blocked outright never reaches `allowed_sites`, so the browsers' rule for a tie never matters. An Enforcer older than this ignores the field and keeps the whole domain blocked. Amended 2026-12-11: the premade YouTube list also allows accounts.youtube.com, because every Google sign-in redirects through it to sign in to YouTube, so blocking it breaks signing in to Google itself.

Amended 2026-12-16: a browser checks `URLBlocklist` only as it loads a page, so a tab open when an Unlock ends stayed usable until it was reloaded by hand. While Distractions are blocked, the Windows tray app now reads the address bar of every Chromium browser window, in front, behind, or minimized, and reloads a tab still on a blocked site, which then shows the blocked page. It posts the window the Reload media command (`APPCOMMAND_BROWSER_REFRESH`), which needs neither focus nor the keyboard, so typing elsewhere isn't interrupted. A tab behind another tab in the same window can't be read, so it plays on until it's switched to. Firefox is left alone, since it reads its policy only as it starts. Amended 2026-12-21: for the same reason a Firefox opened during an Unlock stayed unblocked after it, so Firefox for Windows joined the premade Other browsers list and is paused outside Unlocks; an existing Ledger adds it to that list once.

Amended 2026-12-22: Chrome, Brave, and Edge re-read their policy only when Group Policy announces a refresh, or every 15 minutes. The guard asks for a refresh after each change, but on a PC whose Local Group Policy is empty, as on most home PCs, Windows announces nothing, so a blocklist waited up to 15 minutes and reloading a tab after an Unlock still showed the site. The installer now adds one setting of Voucher's own to Local Group Policy (`Software\Policies\Voucher`, `BrowserPolicyNotices`), which does nothing else, through Windows' Group Policy editor (`IGroupPolicyObject`) so other settings there stay, and the uninstaller removes it again; once Windows has taken the setting out, it also deletes the files Windows made for it (`gpt.ini`, `Registry.pol`, and `ntuser.pol` in ProgramData) that were missing before the install and name no settings now, so a PC whose Local Group Policy was never used is as it was. A PC whose administrator has turned off Local Group Policy processing still waits the 15 minutes. In a Windows 11 VM with Edge, a newly blocked site reached an open tab within 20 seconds with the setting, and not in 30 without it.

Enforcers block websites by writing the Chromium `URLBlocklist` policy (registry on Windows, managed configuration on Android) and suspending or removing every other browser.

## Considered Options

- DNS filtering on the home server over Tailscale: rejected because Tailscale routing through it has already broken LAN traffic twice, and the server going down would break name resolution everywhere.
- A blocker VPN on Android: rejected because Android allows one VPN at a time and it would displace Tailscale.
- A browser extension: rejected because a non-domain Windows PC can only force-install extensions from the Chrome Web Store, which adds store review to every change.

## Consequences

- Links opened in other apps' built-in browsers are not covered.
- Brave on Android honours the managed URLBlocklist (checked on an emulator, 2026-10-07: "This page is blocked"). Every Chrome and Brave release channel receives it.
- Browsers that ignore it (Samsung Internet, Firefox, DuckDuckGo, Opera, Edge) are a premade blocklist, "Other browsers", so they stay suspended outside Unlocks.
- Maintained lists such as the public Invidious and Piped instances are named in blocklists (`list:invidious`); the Ledger fetches them daily and sends their domains to Enforcers. YouTube in search results (`search:youtube`, 2026-12-23) isn't a domain and only Android's Enforcer matches it (ADR 0012); the policy leaves it out.
