# Windows updates are installed by the guard, signed off Actions

On Windows, the guard service finds and installs Voucher's updates. It reads `latest.json` from the latest GitHub release when it starts and every hour (every six hours until 0.1.4), and the tray pop-up offers the newer version. When asked, the guard downloads the installer into Voucher's install folder, which only administrators can change, and runs it only if it carries a signature from Voucher's update key that names the version offered. That key lives only on the machine that signs the Android APKs, not in GitHub Actions. Actions builds the installer; `dev/release-windows-update.sh` signs it there and attaches the signature and `latest.json`.

The guard runs as SYSTEM, so installing needs no administrator's password. That is the point: Voucher is meant to be used from a standard account (ADR 0008), and an updater in the app would run as that account and ask for an administrator every time.

## Considered Options

- Tauri's updater in the app: simplest, but on a standard account every update asks for an administrator's password, and the app downloads the installer into a folder the user can write to, between the check and the run.
- Downloading new installers by hand from Releases, with an alert: works, but nothing tells someone who isn't watching the repository.
- WinGet, with UniGetUI for updates: Voucher would join a public catalog and its reviews, and UniGetUI can't follow a GitHub release directly.
- Signing in Actions with the key as a repository secret: simpler, but anyone who could change a workflow could then ship an installer every PC would install as SYSTEM.

## Consequences

- An update runs the installer silently in update mode, which doesn't uninstall first. Its pre-install step stops the guard so its program can be replaced, and `voucher-guard install` re-points the existing service instead of failing. The browser policy stays in force meanwhile.
- The installer replaces `Voucher.exe`, so the guard closes the app in every session first and notes which ones; the new guard opens it there again, as the user signed in there.
- The Windows workflow installs the last release and this build over it on every change, then has the guard install an update from a test release signed with a throwaway key.
- A release isn't an update until the script has run. Losing the update key means PCs can't update themselves again until they install a build with a new key by hand.
- Version 0.1.0 has no updater, so it's installed over by hand once.
