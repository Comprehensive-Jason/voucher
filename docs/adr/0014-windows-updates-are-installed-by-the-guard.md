# Windows updates are installed by the guard, signed off Actions

On Windows, the guard service finds and installs Voucher's updates. It reads `latest.json` from the latest GitHub release when it starts and every hour (every six hours until 0.1.4), and installs a newer version by itself (only when asked, until 0.1.24). The guard downloads the installer into Voucher's install folder, which only administrators can change, and runs it only if it carries a signature from Voucher's update key that names the version offered. That key lives only on the machine that signs the Android APKs, not in GitHub Actions. Actions builds the installer; `dev/release-windows-update.sh` signs it there and attaches the signature and `latest.json`.

The guard runs as SYSTEM, so installing needs no administrator's password. That is the point: Voucher is meant to be used from a standard account (ADR 0008), and an updater in the app would run as that account and ask for an administrator every time.

An update closes Voucher and opens it again in the tray, so the guard installs one unasked only while no account's Voucher has a window open. A window left open doesn't hold it back forever: once its session has been locked, or behind another account's, for an hour, the update installs anyway. It also waits for Voucher to be running somewhere: during sign-in, Voucher could start under the installer and not be opened again. Until it's installed, the tray pop-up offers it, for updating at once.

## Considered Options

- Tauri's updater in the app: simplest, but on a standard account every update asks for an administrator's password, and the app downloads the installer into a folder the user can write to, between the check and the run.
- Downloading new installers by hand from Releases, with an alert: works, but nothing tells someone who isn't watching the repository.
- WinGet, with UniGetUI for updates: Voucher would join a public catalog and its reviews, and UniGetUI can't follow a GitHub release directly.
- Signing in Actions with the key as a repository secret: simpler, but anyone who could change a workflow could then ship an installer every PC would install as SYSTEM.
- Installing as soon as a release is found: simpler, but it would close Voucher in the middle of a tear or a rule being edited.
- Having the app say when it's in use: exact, but the guard can already tell, since Voucher in the tray has no WebView2 process.

## Consequences

- Each version is tried unasked once, noted in the guard's `data` folder before the installer runs. An installer that fails would otherwise close Voucher again every half minute. After that only the button tries it, until the next release.
- A window left open on a PC that is never locked holds updates back, with only the button to say so. One left open for an hour on a locked PC is closed, along with any rule half edited in it.
- Closing the app loses the focused time it hadn't saved yet, up to about a minute.
- An update runs the installer silently in update mode, which doesn't uninstall first. Its pre-install step stops the guard so its program can be replaced, and `voucher-guard install` re-points the existing service instead of failing. The browser policy stays in force meanwhile.
- The installer replaces `Voucher.exe`, so the guard closes the app in every session first and notes which ones; the new guard opens it there again, as the user signed in there.
- The Windows workflow installs the last release and this build over it on every change, then has the guard install an update from a test release signed with a throwaway key, both by itself and when asked.
- A release isn't an update until the script has run. Losing the update key means PCs can't update themselves again until they install a build with a new key by hand.
- Version 0.1.0 has no updater, so it's installed over by hand once.
