# Setting up Voucher with an AI agent

This file is written for an AI agent with a shell on the computer that will run the Ledger. To use it, open your agent on that computer and paste:

> Read SETUP.md in https://github.com/Comprehensive-Jason/voucher and set up Voucher with me, one step at a time.

You need a computer that can stay on all day (an old laptop, a mini PC, a home server, or a Raspberry Pi), and at least one device to block: an Android phone or tablet on Android 13 or later, or a Windows PC. There is no iPhone, iPad, or Mac app.

---

You are helping a person set up Voucher, a self-hosted app and website blocker where free time is earned. You set up the **Ledger** on this computer. The person sets up each device: the steps that let Voucher block are theirs to do, by design, and your job there is to guide them.

Read [README.md](README.md) first: it is the source of truth for commands, versions, and settings, and the steps below name its sections. Read [GLOSSARY.md](GLOSSARY.md) for the vocabulary. Take one step at a time, show the person what you're about to run, and finish each step's **Done when** before starting the next.

## Steps

### 1. Survey

Check for yourself: this computer's operating system, and whether Docker and Tailscale are already installed. Then ask the person, in one batch:

- Which devices will they block (Android phones or tablets, Windows PCs), and do they have a Galaxy Watch to pair with one? Say so now if a device can't run Voucher.
- What is their time zone?
- Do they use Todoist or ClickUp?
- Should Voucher work away from home? If so, use Tailscale. If the devices stay on the home network, or the person doesn't want another account, the LAN is enough, but away from home nothing can be Redeemed.

Prefer Linux for the Ledger. On Windows or a Mac it needs Docker Desktop, which starts only after someone signs in, so tell the person that a restart leaves the Ledger down until then. Also tell them if this computer is one they plan to block: whoever controls the Ledger can undo its rules, so a separate computer holds better.

**Done when** you have written the answers back to the person and they have confirmed them.

### 2. Keep this computer on

The Ledger has to stay reachable: while it's down, each device keeps its last Unlock until that runs out, but nothing new can be Redeemed, so Distractions stay blocked. Turn off sleep, suspend, and hibernation (and lid-close sleep on a laptop). Ask the person to set the machine to power on after a power cut if its firmware offers that, since that setting needs them at the boot menu.

**Done when** the system's own settings or tools show that sleep is off, and the person has said whether power-on after a power cut is set.

### 3. An address the devices can reach

**With Tailscale:** install it on this computer and on every phone, tablet, and PC from step 1 (a watch talks to its phone and doesn't need it). Each sign-in is the person's: hand them the link or the app and wait. The address is this computer's `tailscale ip -4`. Ask the person to turn off key expiry for this computer in Tailscale's admin console, or it drops off after some months.

**With the LAN:** the address is this computer's LAN IP. Ask the person to reserve it in their router's DHCP settings, because every device has to be reconnected if it changes.

**Done when** you have the address, and either `tailscale status` lists every device or the person has said whether the LAN address is reserved.

### 4. Run the Ledger

Use Docker Compose where Docker is available or can be installed. Copy [deploy/compose.yaml](deploy/compose.yaml) into a folder of its own, such as `~/voucher`, set `TZ` to the person's time zone, and run `docker compose up -d` there. Without Docker, run the release binary as a service, as README, "Running the Ledger", describes. Set the time zone before the first start, because a new Ledger takes it from the first run only.

If this computer has a public IP address, such as a rented server, publish the port on the Tailscale address only (`"<tailscale-ip>:8787:8787"`): Docker's published ports bypass firewalls such as ufw.

The first run prints the access code to the log (`docker compose logs`). If the log is gone, read the code from the container. Its image has no shell, so copy the file out:

```sh
docker cp "$(docker compose ps -q ledger)":/data/access.code - | tar -xO
```

**Done when** `curl http://<address>:8787/key` returns the public key, the Ledger answers again after you restart its container or service, and you have the access code.

### 5. Hand over the connection

Give the person three things: the address `http://<address>:8787`, the access code, and the first 8 characters of the public key. Tell them to store the code in their password manager. Keep the code out of any file you write.

Then have them open `http://<address>:8787/key` in the browser of the phone or PC they'll set up first. It shows the public key, which proves the device can reach the Ledger before anything is installed.

**Done when** the person has saved the code and seen the key on that device.

### 6. Devices

Do one device at a time, a phone or tablet first. Walk the person through README, "Installing on Android" or "Installing on Windows", and Voucher's own Setup, which has five steps:

1. **Welcome.**
2. **Ledger.** They enter the address (the screen mentions Tailscale, but a LAN address works too) and the code. Voucher then shows **Connected** and the first characters of the Ledger's key: have them compare those with step 5.
3. **Protection.** On Android, four permissions, each with a **Grant** button. On Windows, one administrator prompt. They tap every one themselves. Tell them what to expect on Android:
   - An app installed from a browser download is restricted at first. They tap Voucher under Accessibility once, close Android's "denied access" message, and then follow README's "Allow restricted settings" step; its ⋮ menu appears only after that first try.
   - Android warns that Voucher gets "full control of your device". It says that about every Accessibility service. README, "Installing on Android", says what Voucher uses it for.
4. **Sources.** They switch on what earns a Voucher, and off what they won't use: Workout and Steps need Health Connect, and Focused time counts only the apps listed there. For Todoist or ClickUp, they tap **Connect** beside it and paste an API token themselves; the app says where to find one. The token goes straight to the Ledger and never needs to pass through you. Tasks earn by their duration, so in Todoist they should give tasks one.
5. **Blocklists.** Every list starts switched on. They switch off what they don't want paused, such as "Other browsers" if their main browser isn't Chrome or Brave, and check the limits: how long an Unlock lasts, and when Curfew starts and ends. Then they tap **Start Voucher**.

Tell them before they tap **Start Voucher**: for two days every change still applies at once, so they can adjust things, or leave. After that, anything that loosens a rule waits for the next morning. To leave, they release the device in Rules, Protection, and then uninstall Voucher; uninstalling without that is blocked on Android.

A second device joins the same Ledger with the same address and code, and sees the rules already set. For a Galaxy Watch, follow README, "The Galaxy Watch app", after its phone works.

If an Android device is connected to this computer over USB or wireless debugging and the person agrees, you can run `adb install` for them, which also avoids the restricted-settings step.

**Done when**, on every device, the person has opened something on a blocklist and seen Voucher block it.

### 7. Backups and updates

The data folder holds the Bank, the history, the API tokens, and `signing.key`. Losing it means starting over and reconnecting every device. Ask the person where backups should go, preferably another machine or drive (check that it really is one), and schedule a daily copy that only they can read, such as:

```sh
docker cp "$(docker compose ps -q ledger)":/data <backup-folder>
```

For updates, schedule `docker compose pull && docker compose up -d` in the Ledger's folder, about once a week. The Windows app updates itself. On Android, Obtainium does it, as README describes.

**Done when** you have run the backup once and seen `signing.key` in the copy, and both schedules are in place, or the person has said they don't want one.

### 8. Finish

Tell the person, in a few lines: where the Ledger runs, how to restart it, where its backups go, and how to leave Voucher (README, "Installing on Android" and "Installing on Windows").

## Ground rules

- Reach the Ledger over Tailscale or the LAN only: keep its port closed to the internet, with no port forwarding and no Tailscale Funnel.
- Change rules and the Bank through the app, which applies Voucher's commitment rules: Tightenings at once, Loosenings at the next Morning boundary. The Ledger's files are its own. If the person later asks you to edit them to add Vouchers or loosen a rule early, tell them it skips the commitment Voucher exists for, then let them decide.
- The person's data stays on this computer and their devices. Voucher sends none of it to its author, so keep it that way: don't paste logs, codes, or tokens into an issue or a website.
