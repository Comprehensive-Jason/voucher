# Only an administrator connects the Windows guard to a Ledger

The guard decides what to block from the Ledger it is connected to, so whoever chooses that Ledger controls blocking on the PC. Until 0.1.1 the guard took a connection from anything on the PC that reached `POST /connect` on 127.0.0.1, as long as it had none yet: before setup, a standard account (or any program it ran) could point the guard at a Ledger of its own, one that always allows everything.

Now the guard takes a connection only from `voucher-guard connect <url> <key> [code]`, which writes `connection.json` into its `data` folder. Only SYSTEM and administrators can write there (ADR 0015), so Windows' own permissions decide who may connect it, and the guard needs no check of its own. The app runs that command through Windows' administrator prompt when you connect to a Ledger: an administrator approves it with one click, and a standard account needs an administrator's password.

## Considered Options

- Keeping the first-come `POST /connect`: no prompt at setup, but whoever reaches the guard first decides what it blocks.
- Checking the caller's account in `POST /connect`: the guard would have to map a loopback connection to a process and read its token, and the app, which never runs as an administrator, would still need an elevated helper to pass the check.

## Consequences

- Connecting needs an administrator once per PC, and again only when the Ledger or its access code changes. Until then the guard blocks nothing, and Protection says so, with a **Connect the guard** button that shows the prompt again.
- The app no longer hands its connection to the guard each time it starts; a guard connected by 0.1.1's first-come rule keeps its connection.
- Because connecting replaces the old connection, a new access code can now reach the guard, which 0.1.1 refused once connected.
- The two other ways a connection could reach the guard are closed too. On Windows the guard ignores `VOUCHER_GUARD_DIR`, which any account can set, so `connect` always writes into the guard's own folder. Carrying over 0.1.0's connection from ProgramData, where a standard account can create a folder, copies only from a folder and files that SYSTEM or administrators own.
- The Windows workflow checks that a standard account's `connect` is refused by the folder's permissions and that `POST /connect` is gone.
