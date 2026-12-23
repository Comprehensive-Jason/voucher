# Your data stays on your Ledger

Voucher works best when it knows a lot: every app's hours on every device, the sites you visit, your tasks, workouts, steps, sleep, calendars, and where you were when you checked in to a plan. That is too much to hand to anyone else, so Voucher is self-hosted only. Each person runs their own Ledger, and nothing Voucher records ever reaches the project or its author.

Voucher is free. It takes donations (GitHub Sponsors and Ko-fi), never payments for hosting or for handling anyone's data, so there is no customer account and no reason for the project to hold any.

## Considered Options

- A paid hosted Ledger: easier to set up, since nobody would need a home server, but the project would hold the most private data Voucher has, for everyone at once.
- A hosted Ledger that keeps data encrypted so the host can't read it: the Ledger has to read Activity sources and sign Unlocks, so it needs the data in the clear.
- Self-hosted, paid for by donations: chosen. Setup is harder, and Running the Ledger in the README has to carry that.

## Consequences

- Release builds carry no Ledger address (`VOUCHER_LEDGER_URL` is for development builds only). Setup asks for one, and the device keeps its own connection.
- Voucher sends no telemetry, crash reports, or usage counts anywhere. A change that would send anything to the project, or to a service it chooses on the user's behalf, needs its own ADR first.
- The only connections Voucher makes beyond your own Ledger and devices are to services you set up or that are public: your Ledger calls Todoist and ClickUp with your token and fetches the public Invidious and Piped instance lists, and the Windows guard downloads updates from GitHub. Counterfoil sends Ledger data only to the AI you connect it to.
- The AGPL lets anyone else run a hosted Ledger, as long as they publish their changes. Whoever does holds their users' data, not this project.
