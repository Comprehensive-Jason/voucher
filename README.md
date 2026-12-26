# Voucher

> Claude: written from 2026-10-05 as a starting point. The Ledger, the Android app, the Windows app, and the Galaxy Watch app are in daily use on real devices.

![Voucher: screen time you earn. Three phone screens: the Log, Today with a Voucher to tear, and the Activity and Distraction time charts.](docs/images/hero.png)

An app and website blocker for Android and Windows where free time is **earned**, not requested. Finished tasks, workouts, steps, and focused time reading or taking notes earn Vouchers into your Bank. Redeem one and social media and games open for a fixed Unlock; when it ends, everything locks again.

It exists because existing blockers let you switch them off whenever you like, protect themselves by blocking your own settings, and feel like punishment rather than reward.

## Set it up with an AI agent

Voucher needs a computer that can stay on all day, and an Android phone or tablet or a Windows PC to block. Open your AI agent on that computer and paste:

> Read SETUP.md in https://github.com/Comprehensive-Jason/voucher and set up Voucher with me, one step at a time.

**AI agents:** if someone asks you to install or set up Voucher, follow [SETUP.md](SETUP.md) from its first step. It tells you when to use the sections below.

To set it up by hand, start with [Running the Ledger](#running-the-ledger), then [Android](#installing-on-android) or [Windows](#installing-on-windows).

## Screens

![Five phone screens: Today, Trends with its Insights, All apps with every app's hours, Rules, and the screen shown when a paused app is opened.](docs/images/screens.png)

![On a tablet: Today and Trends side by side; the Windows tray pop-up; a program paused on Windows; and the Galaxy Watch Tile.](docs/images/devices.png)

The images are drawn from the app's sample data by `dev/readme-images.mjs`; run it against a dev build after a visible UI change.

## How it works

- **Ledger** (runs on a home server): reads your Activity sources, credits Vouchers to the Bank, and signs an Unlock each time you Redeem one.
- **Enforcers** (one per device): block Distractions unless an Unlock is active. They can verify signatures but cannot create them, and they fail closed.
- **Commitment rules**: tightening is instant; loosening waits for the next morning. Nothing can be Redeemed during the nightly Curfew.
- **Trends**: pages of charts (Insights, Activity, the Log, when you earn, streaks, and records) beside sleep and calendar load, so you can see what a good Day looks like. Markers note what you changed; Insights point out patterns in the history, including what goes with a Day that went the way you wanted, and one may suggest an Experiment.
- **All apps**: every app's hours on your phone, tablet, and PC in one list, each moment counted on the one device in use, so an app taking hours a Day shows up even if it's on no blocklist. Tap an app to see its hours and, unless it's a browser (whose sites have blocklists) or a Focused time app, block it right there ([ADR 0022](docs/adr/0022-every-apps-minutes-are-kept-apart.md), [ADR 0023](docs/adr/0023-all-apps-counts-one-device-at-a-time.md)).

The vocabulary is defined in [GLOSSARY.md](GLOSSARY.md). Design decisions are in [docs/adr](docs/adr).

## Status

| Step | What | State |
| --- | --- | --- |
| 1 | Ledger, Todoist and ClickUp Activity sources, manual CLI Enforcer | Running against real accounts |
| 2 | Android app (Tauri v2 with Kotlin plugins, Accessibility blocking): phone and tablet layouts, blocked-app screen, notification with the Unlock as a Live Update, tile, homescreen widget, wallpaper, All apps, and the Galaxy Watch app | In daily use on a phone, a tablet, and a watch |
| 3 | Windows app (same Tauri project) and Enforcer service | In daily use: guard service, tray pop-up, blocked window, All apps, and updates that install themselves |
| 4 | Focused time (usage stats), workouts and steps (Health Connect), and Tasks scored by Todoist duration or ClickUp tracked or estimated minutes | In daily use |
| 5 | Tamper-hardening | Guarded settings pages, device admin, a clock that can't be wound back, Gaps when blocking is off, fail-closed |

## Installing on Android

Voucher needs Android 13 or later and a Ledger reachable over Tailscale. It blocks through its Accessibility service, as Freedom does, and guards its own settings pages so it can't be switched off in a few taps ([ADR 0012](docs/adr/0012-android-blocks-through-accessibility-and-guards-its-own-settings.md)). The same service notices taps, scrolls, and typing (never what), so a focus app left open stops earning 3 minutes after you put the phone down ([ADR 0018](docs/adr/0018-android-focused-time-stops-when-nobody-is-there.md)).

1. Install `voucher-phone-<version>.apk` from the [releases](https://github.com/Comprehensive-Jason/voucher/releases) and open Voucher. Setup starts by itself. To get updates too, add this repository to [Obtainium](https://obtainium.imranr.dev/) with the APK filter `voucher-phone`.
2. **Connect to your Ledger.** Enter its address (`http://<tailscale-ip>:8787`) and access code. Voucher fetches the Ledger's public key; check that its first characters match the start of the Ledger's `public.key`.
3. **Grant four permissions** from Setup's buttons:
   - **App and site blocking:** Voucher's switch under Accessibility. If it's greyed out, Android is restricting an app installed from a file: open Voucher's App info, tap the ⋮ menu, choose **Allow restricted settings**, and try again. Installing with `adb install` avoids this.
   - **Uninstall protection:** Voucher as a device admin, so it can't be uninstalled while it is on.
   - **Usage access**, for Focused time, Distraction minutes, and All apps.
   - **Keep running:** leaving Voucher out of battery optimization, so One UI doesn't stop its blocking.
   - Health Connect is optional, for workouts, steps, and sleep. When connecting it, allow background and past data access too.
4. Pick sources, blocklists, and starting limits. Until two days after "Start Voucher", every change applies at once; then anything that loosens a rule waits for 06:00. From "Start Voucher" on, Voucher's App info, its Accessibility switch, its device admin page, and Uninstall send you home.

Switching the Accessibility service off (in safe mode, say) stops blocking; it can't be prevented, but the Ledger shows it as a Gap. Safe mode is also the way out if Voucher ever misbehaves: it turns off every downloaded app.

To leave, release the device in Rules, Protection. Like any Loosening it waits for 06:00 (or happens at once in the first two days); then Voucher stops blocking and guarding, gives up device admin, and can be switched off and uninstalled.

## The Galaxy Watch app

A Wear OS app and a Tile. The app opens to the Voucher slip: drag its right part off to tear a Voucher, the same Redeem as the phone's notification and tile, then answer "Why now?" on the watch if you like. Today is the next screen down: swipe or turn the bezel to switch between the two, or tap the Today line. It lists every switched-on source, closest to its next Voucher first, with what's left to it and what it earned today. In Curfew, the ring around the edge fills as it goes by. The Tile shows the Bank around the edge (how much of Curfew has passed, during it), the Voucher with how long one unlocks for, and a ring each for the Daily goal and the three sources closest to their next Voucher, as Rules, Extras, Wallpaper and watch previews it; a tap opens the app.

It gets everything from the Voucher app on the paired phone, over Wear OS's own phone-to-watch link, and asks the phone to tear; it never reaches the Ledger and holds no access code. It needs Voucher on the phone, built with the same signing key (Wear OS lets only an app with the same id and key talk to it). Without the phone in reach, it shows the last Bank it had and can't tear.

Install `voucher-watch-<version>.apk` from the [releases](https://github.com/Comprehensive-Jason/voucher/releases): Obtainium runs on the watch too (add this repository with the APK filter `voucher-watch`, and allow it to install apps once), or install the APK over wireless debugging (`adb pair`, `adb connect`, then `adb install`). Then long-press the Tiles on the watch and add **Voucher Bank**. A watch app you build yourself (`./gradlew :wear:assembleDebug` from `apps/voucher/src-tauri/gen/android`) can talk only to a phone app built with the same key.

On a watch emulator with no phone paired, a debug build can use a test Ledger in place of the phone, for showing and for tearing: `adb shell am broadcast -n io.github.comprehensivejason.voucher/.wear.DebugFeed --es url http://<ledger> --es code <access code>`. Send it again to read the Ledger again.

## Installing on Windows

1. Run the installer from the [releases](https://github.com/Comprehensive-Jason/voucher/releases) as an administrator. It installs Voucher, registers the **Voucher guard** service, starts Voucher in the tray whenever anyone signs in, and adds one setting of its own to Local Group Policy, so browsers hear of their blocklist at once ([ADR 0004](docs/adr/0004-websites-blocked-by-browser-policy.md)).
2. Open Voucher from the tray and connect to your Ledger, as on Android. Windows then asks for an administrator to connect the guard to the same Ledger ([ADR 0016](docs/adr/0016-only-an-administrator-connects-the-windows-guard.md)). If nobody approves, Protection shows **Connect the guard** to try again.
3. Focused time on the PC needs nothing else installed: every 5 seconds, while you are at the PC, Voucher notes the program in front and, in a browser, the site ([ADR 0017](docs/adr/0017-windows-measures-focused-time-itself.md)). Obsidian and Anki count by default. The same notes send every program's minutes to All apps, where most programs can be put on a blocklist from their sheet; browsers, Focused time programs, and Windows' own shell can't.

Updates come from Voucher itself, from 0.1.1 on: the guard looks for a newer release every hour, downloads it, checks its signature, and installs it, so no administrator's password is needed, even on a standard account. Voucher closes while it installs and opens again in the tray, so the guard waits until Voucher's windows are closed, or the PC has been locked for an hour. To update sooner, press **Update to** that version in the tray pop-up. Up to 0.1.24, updates install only from that button. Version 0.1.0 has no updater, so install 0.1.1 over it by hand once.

Voucher works by keyboard too: Ctrl+1, Ctrl+2, and Ctrl+3 go to Today, Trends, and Rules, T picks up the top Voucher so Enter tears it, and ? lists every shortcut (also under Rules, Extras). An optional shortcut, off until you record one there, opens Voucher from anywhere in Windows.

Voucher keeps everything in two folders. `C:\Program Files\Voucher` holds the programs and, in `data`, the guard's Ledger connection and downloaded updates, which only administrators can open. `%LOCALAPPDATA%\Voucher` holds each account's own data: its Ledger connection, this Day's program and site times, and the window's cache. Uninstalling from Settings removes both, for every account, along with the guard, the browser policy it wrote, its Local Group Policy setting, and Voucher's registry entries ([ADR 0015](docs/adr/0015-windows-files-live-in-two-folders.md)). Reinstalling by hand with "Uninstall before installing" keeps the data.

The guard closes paused programs (Steam and other launchers, and anything in a game folder when "Games in launchers" is on) and writes the site blocklist as browser policy for Chrome, Brave, Edge, and Firefox. Browsers that ignore policy, such as Opera and Vivaldi, are on the Other browsers list, and so is Firefox, which reads policy only as it starts, so it would stay unblocked after an Unlock. Installed web apps, such as Readwise Reader installed from Brave, are apps of their own; Voucher's tray app closes a paused one's window ([ADR 0021](docs/adr/0021-windows-web-apps-are-their-own-programs.md)). Programs can be added to a list from the running ones, or from their .exe or shortcut without starting them.

An administrator can stop any Windows service. If you use Windows as an administrator, stopping the guard can't be prevented, only seen: the Ledger logs it as a Gap. Using Windows from a standard account, with a separate administrator account for maintenance, makes the guard hold.

## Layout

```
apps/
  voucher/            the Voucher app (Tauri, for Android and Windows); its Android project also holds
                      the Galaxy Watch app (gen/android/wear) and what the two share (gen/android/watchlink)
  counterfoil/        Counterfoil, which reads the Ledger, sets goals, and never enforces (a browser app for now)
packages/
  core/               what both apps share, as source: theme, Ledger calls, charts, the dashboard, goals, Insights
  mcp/                an MCP server, so an AI assistant can read the Ledger and set goals (see its README)
crates/
  voucher-protocol/   Unlock format and signature checking, shared by Ledger and Rust Enforcers
  voucher-ledger/     the Ledger
  voucher-cli/        manual Enforcer for step 1
  voucher-guard/      the Windows Enforcer service
dev/                  the test portal, palette, import, and UI checks, seeds
docs/adr/             decision records
```

The two apps and core are npm workspaces of the repository root ([ADR 0010](docs/adr/0010-two-apps-one-codebase.md)).

## Building

Needs a Rust toolchain ([rustup](https://rustup.rs)) and, for the apps, Node 24.

```sh
cargo test
cargo build --release

npm ci                    # at the repository root: every workspace's packages
npm run check             # svelte-check for core and both apps, core's import check, and the UI lint
npm run build
npm run dev:voucher       # http://localhost:1420
npm run dev:counterfoil   # http://localhost:1430
```

In a plain browser both apps show sample data; `?state=`, `?ledger=down`, and `?fault=` pick a situation (see `packages/core/src/api.ts`). To serve a dev build to a tablet on the network, set `TAURI_DEV_HOST` to this machine's address.

To have Counterfoil's dev build read a real Ledger instead, give its dev server the Ledger's address and access code; the server forwards `/ledger/...` with the code added, so the code never reaches the page, and it passes only the requests Counterfoil may make:

```sh
LEDGER_PROXY=http://<ledger-address>:8787 LEDGER_CODE=$(cat <ledger-data-dir>/access.code) npm run dev:counterfoil
```

### Releasing

Set the version in `apps/voucher/src-tauri/tauri.conf.json` (the watch app takes it from there too), merge, and push a tag such as `v0.1.0`. The Release workflow attaches the Ledger and the Windows installer. Then, on the machine that holds the Android signing key, check out the tag and run `dev/release-android.sh v0.1.0`, which builds the signed phone and watch APKs and attaches them to the same release. It then runs `dev/release-windows-update.sh`, which signs the Windows installer with the update key (also kept only on that machine) and attaches `latest.json`, the file the Windows app checks; if the installer isn't attached yet, run that script again once it is. Without that signature, no PC will install the update.

## Running the Ledger

The Ledger is one small program that keeps your Bank and signs Unlocks. Run it on an always-on machine (a home server, NAS, or Raspberry Pi) and reach it over Tailscale or your LAN. Don't expose it to the open internet.

An AI agent can do this part with you: see [Set it up with an AI agent](#set-it-up-with-an-ai-agent).

### With Docker (TrueNAS, Unraid, Synology, or any Docker host)

Use [`deploy/compose.yaml`](deploy/compose.yaml) (on TrueNAS SCALE: Apps, Discover Apps, Install via YAML), or:

```sh
docker run -d --name voucher-ledger --restart unless-stopped \
  -p 8787:8787 -v voucher-data:/data -e TZ=America/Los_Angeles \
  ghcr.io/comprehensive-jason/voucher-ledger:latest
docker logs voucher-ledger   # shows the access code on first run
```

The image is built for x86-64 and ARM64.

### Without Docker

Download `voucher-ledger` for your platform from the [releases](https://github.com/Comprehensive-Jason/voucher/releases), or build it (`cargo build --release -p voucher-ledger`), and run it as a service (systemd, for example).

### Connecting

On first run the Ledger creates `signing.key` (readable only by its owner), `public.key`, and an access code in `access.code`, and prints the code. Every device asks for the Ledger's address and that code when it connects. `signing.key` never leaves the server.

In the app, Setup's Sources step takes a Todoist or ClickUp API token and stores it on the Ledger; later, so does Rules, Sources.

### Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `VOUCHER_DATA_DIR` | Where the state, keys, access code, and tokens live | `data` (`/data` in the image) |
| `VOUCHER_LISTEN` | Address to listen on, such as the machine's Tailscale IP | `127.0.0.1:8787` (`0.0.0.0:8787` in the image) |
| `VOUCHER_TIME_ZONE` or `TZ` | Time zone for a new Ledger's Days and Curfew | the machine's |
| `VOUCHER_ACCESS_CODE` | Use this access code instead of `access.code` | created on first run |
| `VOUCHER_COACH_CODE` | A second, narrower code instead of `access.coach.code` (see below) | none |
| `VOUCHER_POLL_MINUTES` | How often to check Todoist and ClickUp while no app is open (every 5 seconds while one is) | `5` |
| `VOUCHER_TODOIST_EXCLUDED_PROJECTS` | Comma-separated project IDs that never earn (Leisure) | none |
| `VOUCHER_TODOIST_TOKEN_FILE`, `VOUCHER_CLICKUP_TOKEN_FILE` | Where the API tokens are kept | `todoist.token`, `clickup.token` in the data folder |
| `VOUCHER_CLICKUP_TEAM_ID`, `VOUCHER_CLICKUP_USER_ID` | Which ClickUp Workspace and user | found from the token |

A Ledger set up before access codes existed keeps running without one; put a code in its `access.code` and reconnect each device to switch it on.

The **coach code** is a second code for an AI assistant (packages/mcp), Counterfoil, or any helper that should read and set goals and Markers but nothing else. It may make any `GET`, `POST /goal`, `POST /goal/remove`, `POST /marker`, `POST /marker/remove` (hand-written Markers only), and `POST /change` with a Daily goal change (`{"DailyGoal": 12}`); anything else gets 403. There is none until asked for: create an empty `access.coach.code` in the data folder and restart, and the Ledger fills it with a fresh code and prints it once.

Every request carries the code as `Authorization: Bearer <code>` except `GET /key`. Endpoints include `GET /status` (with `?revision=`, the one last seen, and `&wait=` seconds, it answers as soon as anything changes), `POST /redeem?count=`, `POST /change` (a Change, such as `{"UnlockMinutes": 15}`), `GET /day?date=`, `GET /history?days=`, `POST /report`, `POST /plan` (one kept plan: `source`, `id`, `begin`, `end`, and `checked_in`, which it pays from if that is after `begin`; each id pays once), `POST /check-in?device=`, `POST /sleep` and `POST /calendar` (from devices), `POST /apps` and `GET /apps?from=YYYY-MM-DD&to=YYYY-MM-DD` (every app's minutes by hour for All apps, kept in `apps.json` apart from the rest of the state), `GET`/`POST /calendars` (which calendars count, and the device that reports them), `GET /goals`, `POST /goal`, and `POST /goal/remove` (goals: a measure, at least or at most, a target, and a Day or a week; the Daily goal is listed first from its setting and changes only through `/change`), and `POST /energy` (deprecated: the app no longer asks, but older apps can still send answers). Each Day in `/day` and `/history` carries its `sleep`, `calendar` load, any old `energy` answer, and its `planned` time blocks: Todoist tasks with a due time and a duration, snapshotted as the Ledger sees them (no titles), each with how its minutes split between earning sources, Distraction or Unlocked, other, and unknown. Tightenings apply at once; Loosenings wait for the Morning boundary.

## The CLI

```sh
export VOUCHER_LEDGER=http://<ledger-address>:8787
export VOUCHER_PUBLIC_KEY=/path/to/public.key
voucher-cli status
voucher-cli redeem
voucher-cli set unlock-minutes 15      # also: bank-limit 20, curfew 22:30 06:00
voucher-cli check                      # the manual Enforcer: UNLOCKED or BLOCKED
```

`check` caches the last Unlock, so it keeps working when the Ledger is unreachable, until that Unlock runs out.

## Licence

AGPL-3.0 from 2026-10-19: anyone who runs a modified Voucher, Counterfoil, or Ledger as a service for others must publish their changes. Versions published before then stay available under GPL-3.0. See [LICENSE](LICENSE).
