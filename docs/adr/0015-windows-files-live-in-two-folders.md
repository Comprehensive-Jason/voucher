# Windows files live in two folders, and uninstalling removes both

On Windows, everything Voucher keeps is in two folders. `C:\Program Files\Voucher` holds the programs and, in `data`, the guard's files: the Ledger connection with its access code, the last status, and downloaded updates. Only SYSTEM and administrators can open `data`. `%LOCALAPPDATA%\Voucher` holds each account's own files: the app's Ledger connection, site times, and WebView2's data (Tauri's `appDirectoriesOverride` puts all of them there). A real uninstall runs `voucher-guard uninstall --purge`, which removes `data`, every account's Voucher folder (found through the profile list, never following a link a user could plant), the browser policy keys the guard created, and the installer's own registry key.

One folder isn't possible. The guard decides what to block from its files, so a standard account mustn't be able to change them, while the app runs as that account and WebView2 won't start without a folder it can write to. A writable folder inside the protected one would let a user swap it for a link, and the uninstaller, running as an administrator, would then delete wherever the link points. WebView2 also can't share one folder between accounts.

## Considered Options

- Tauri's defaults: the app's data split between Roaming and Local folders named after the identifier, and the guard's in ProgramData. Three places, two of them named in a way nobody would look for.
- One folder in Program Files with a writable subfolder for the app: rejected for the link attack above.
- Moving site times into the guard, to shrink the per-account folder: WebView2's folder would still be needed, so it saves nothing.

## Consequences

- The installer runs the uninstaller in place when someone reinstalling by hand picks "Uninstall before installing", while Windows runs a copy from a temporary folder. The uninstall hook purges only in the second case, so a reinstall keeps the data. Updates don't run the uninstaller at all.
- Version 0.1.0's folders are moved on first start: the guard copies its files out of ProgramData, and the app moves its two folders' contents into `%LOCALAPPDATA%\Voucher`.
- The Windows workflow lists the PC's folders, services, and registry keys before installing and after uninstalling, with a second account and a planted link, and fails on any difference.
- Windows itself still records some traces no uninstaller removes, such as Prefetch and the program compatibility logs.
