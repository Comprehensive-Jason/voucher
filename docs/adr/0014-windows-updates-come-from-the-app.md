# Windows updates come from the app, signed off Actions

On Windows, Voucher updates itself with Tauri's updater: it reads `latest.json` from the latest GitHub release when it starts and every six hours, and the tray pop-up offers the newer version. The installer must carry a signature from Voucher's update key, which lives only on the machine that signs the Android APKs, not in GitHub Actions. Actions builds the installer; `dev/release-windows-update.sh` signs it there and attaches the signature and `latest.json`. The signature names its version, and the app requires that (`requireSignedVersion`), so an old installer can't be passed off as a new one.

## Considered Options

- Downloading new installers by hand from Releases, with an alert: works, but nothing tells someone who isn't watching the repository.
- WinGet, with UniGetUI for updates: Voucher would join a public catalog and its reviews, and UniGetUI can't follow a GitHub release directly.
- Signing in Actions with the key as a repository secret: simpler, but anyone who could change a workflow could then ship an installer every PC would accept, and the installer runs as an administrator and replaces a SYSTEM service.

## Consequences

- An update runs the installer in update mode, which doesn't uninstall first. Its pre-install step stops the guard so its program can be replaced, and `voucher-guard install` re-points the existing service instead of failing. The browser policy stays in force meanwhile. The Windows workflow installs the last release and this build over it on every change.
- Installing asks for an administrator: the installer is per-machine. On a standard account, that's the administrator's password.
- A release isn't an update until the script has run. Losing the update key means PCs can't update themselves again until they install a build with a new key by hand.
- Version 0.1.0 has no updater, so it's installed over by hand once.
