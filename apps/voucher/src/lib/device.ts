// What only Voucher does on its own device, through its Rust and Kotlin
// sides: Today and tearing Vouchers, setup and the connection, protection,
// on-device usage, installed apps, calendars, and sharing an export. In a
// plain browser each answers with sample data ($core/sample.ts loads only
// when it's asked, so never in an installed app). Ledger requests themselves
// are in $core/api.ts, which every app shares.
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { forgetPremade, inTauri, ledger, watched } from "$core/api";
import { goals } from "$core/goals.svelte";
import { rememberSources } from "$core/colors.svelte";
import { noteSuccess } from "$core/health.svelte";
import type { DeviceCalendars, DeviceUsage, Protection, SourceProgress, Today } from "$core/types";

/** Calls the phone's own side (Kotlin), through the Rust `device` command. */
export function device<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>("device", { command, args: args ?? null });
}

/** The version of the app installed here ("0.1.57"), or "Preview" in a browser. */
export function installedVersion(): Promise<string> {
  return inTauri ? getVersion() : Promise.resolve("Preview");
}

/** The browser preview's `?fault=no-read`: a tear goes through, and the
 *  Ledger stops answering right after it (to see how a torn Voucher shows
 *  when no answer follows). */
const noRead = !inTauri && typeof location !== "undefined" && new URLSearchParams(location.search).get("fault") === "no-read";
let silent = false;

export async function today(): Promise<Today> {
  const t = await watched(() => {
    if (silent) throw new Error("Can't reach the Ledger: the preview's no-read fault");
    return inTauri ? invoke<Today>("today") : sampleToday();
  }, "GET", "today");
  // Today names each source and carries its colour. The preview's doesn't: its colours come with /status.
  if (inTauri) rememberSources(t.sources);
  return t;
}

/** Today as soon as it changes from the `revision` last seen, or in 25
 *  seconds if it doesn't. Null if the Ledger can't be waited on, which says
 *  nothing yet about whether it can be reached. */
export async function nextToday(revision: string): Promise<Today | null> {
  if (!inTauri) return null;
  let t: Today;
  try { t = await invoke<Today>("today", { revision }); } catch { return null; }
  noteSuccess();
  rememberSources(t.sources);
  return t;
}

/** Has the phone apply the Ledger's latest answer now (a no-op on a PC and
 *  in the browser preview), so an app a tear unlocked opens at once rather
 *  than being blocked until the Enforcer's next pass, up to 30 seconds on,
 *  and an answered Curfew question's notification clears at once too. */
export function applyNow(): void {
  if (inTauri) device("refresh").catch(() => {});
}

/** Tears `count` Vouchers; the Today after it, or null when the tear went
 *  through but the Ledger didn't answer the read after it. */
export function tear(count: number): Promise<Today | null> {
  if (inTauri) return watched(() => invoke<Today | null>("tear", { count }));
  return watched(async () => {
    if (noRead) { silent = true; return null; }
    const t = await sampleToday();
    const now = Math.floor(Date.now() / 1000);
    const from = t.unlockEndsAt && t.unlockEndsAt > now ? t.unlockEndsAt : now;
    return { ...t, bank: t.bank - count, unlockEndsAt: from + count * t.unlockMinutes * 60,
      unlockStartedAt: t.unlockStartedAt ?? now, unlockVouchers: t.unlockVouchers + count, sickLeft: t.sickLeft === null ? null : Math.max(0, t.sickLeft - count), keptReason: t.unlockEndsAt ? "bored" : null };
  }, "POST", "tear");
}

function sampleSources(): SourceProgress[] {
  const s = (id: string, kind: SourceProgress["kind"], every: number, progress: number, earned: number, on = true) =>
    ({ id, kind, on, every, progress, earned });
  return [
    s("tasks", "tasks", 30, 20, 7), s("workout", "workout", 15, 9, 1),
    s("obsidian", "focus", 30, 18, 2), s("readwise", "focus", 30, 22, 1), s("moonreader", "focus", 30, 9, 0),
    s("anki", "focus", 30, 6, 0), s("steps", "steps", 2000, 1450, 1), s("plans", "plans", 30, 20, 2),
  ];
}

async function sampleToday(): Promise<Today> {
  const { sampleSickLeft } = await import("$core/sample");
  const state = new URLSearchParams(location.search).get("state") ?? "locked";
  const now = Math.floor(Date.now() / 1000);
  const base: Today = {
    bank: 9, bankLimit: 24, unlockMinutes: 10, unlockEndsAt: null,
    curfewActive: false, curfewStart: "22:00", curfewEnd: "06:00",
    day: "2026-10-07", goalDone: 11, goalTarget: 16, streakDays: 4,
    sources: sampleSources(),
    log: [
      { kind: "earned", at: new Date(Date.now() - 3 * 3600_000).toISOString(), task: "todoist:1", title: "Weekly review", kept: false },
    ],
    unlockStartedAt: null, unlockVouchers: 0, keptReason: null, curfewRoomMinutes: null, sickMost: 6, sickLeft: sampleSickLeft(),
    blocklists: ["Instagram", "YouTube", "Reddit", "Games"],
  };
  switch (state) {
    case "running": return { ...base, bank: 7, unlockEndsAt: now + 17 * 60 + 12, unlockStartedAt: now - 2 * 60 - 48, unlockVouchers: 2 };
    case "curfew": return { ...base, bank: 8, curfewActive: true };
    case "full": return { ...base, bank: 24 };
    case "goalmet": return { ...base, goalDone: 16, streakDays: 5 };
    case "streaklost": return { ...base, goalDone: 0, streakDays: 0 };
    case "sickspent": return { ...base, sickLeft: 0 };
    case "empty": return { ...base, bank: 0 };
    default: return base;
  }
}

/**
 * Every Day as CSV from the Ledger (`GET /export/days.csv`), handed to
 * Android's share sheet on the phone and tablet (Obsidian, Drive, a file
 * manager), saved where the user picks in Windows' save dialog on a PC, or
 * downloaded in a plain browser. The same URL works with curl and the access
 * code, for scripts; the file saved on a PC differs only in starting with a
 * byte order mark, for Excel. Answers the file's path when it was saved on a
 * PC, and null otherwise (shared, downloaded, or the save dialog cancelled).
 */
export async function exportDays(): Promise<string | null> {
  const csv = await ledger<string>("GET", "/export/days.csv");
  const name = `voucher-days-${new Date().toISOString().slice(0, 10)}.csv`;
  if (inTauri && /android/i.test(navigator.userAgent)) {
    await device("share", { title: name, text: csv });
    return null;
  }
  if (inTauri && onWindows) return device<string | null>("saveCsv", { name, text: csv });
  const url = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
  const a = Object.assign(document.createElement("a"), { href: url, download: name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return null;
}

/**
 * Today's on-device usage. Null when the phone can't measure it (no usage
 * access yet, or not running on Android).
 */
export async function deviceUsage(): Promise<DeviceUsage | null> {
  // A dev build pointed at the test portal (VITE_TEST_PORTAL in a local env
  // file) shows the portal's made-up Distraction time instead of this device's.
  const portal = import.meta.env.DEV ? import.meta.env.VITE_TEST_PORTAL : undefined;
  if (portal) {
    try { return await (await fetch(`${portal}/api/usage`)).json(); } catch { /* fall through */ }
  }
  if (!inTauri) {
    return { measured: true, apps: [{ label: "Instagram", minutes: 14 }, { label: "YouTube", minutes: 8 }, { label: "Reddit", minutes: 4 }],
      blockedOpens: 23, closedWithoutTearing: 21,
      attempts: [{ label: "Instagram", count: 14 }, { label: "YouTube", count: 6 }, { label: "Reddit", count: 3 }] };
  }
  try {
    return await device<DeviceUsage | null>("usage");
  } catch {
    return null;
  }
}

/** Wraps a look at this device, keeping its last answer in `now`. Looks can
 *  overlap (a poll, coming back to the app, a button), so one that started
 *  earlier but answers later gives the newer answer instead of its own. */
function newestLook<T>(look: () => Promise<T>) {
  let asked = 0, shown = 0;
  let last: T | null = null;
  return {
    now: () => last,
    ask: async (): Promise<T> => {
      const mine = ++asked;
      const answer = await look();
      if (mine < shown) return last as T;
      shown = mine;
      return (last = answer);
    },
  };
}

const protectionLook = newestLook(checkProtection);
/** The last protection check, for a screen to start from (see statusNow). */
export const protectionNow = protectionLook.now;

/** The phone's protection parts. Null outside Android. */
export const protection = protectionLook.ask;
async function checkProtection(): Promise<Protection | null> {
  if (!inTauri) {
    const q = new URLSearchParams(location.search);
    const p = q.get("protection");
    return { blocking: p !== "off" && p !== "unconnected", admin: p !== "off", usageAccess: p !== "off", battery: p !== "off" && p !== "partial",
      notifications: p !== "off", unconnected: p === "unconnected", unwritten: p === "unwritten" ? ["Chrome", "Brave", "Edge", "Firefox"] : [],
      live: (q.get("live") ?? undefined) as Protection["live"] };
  }
  try {
    return await device<Protection>("protection");
  } catch {
    return null;
  }
}

/** Opens the system screen that turns on one protection part (for notifications, Android's own prompt). */
export async function fixProtection(part: keyof Protection): Promise<void> {
  if (inTauri) await device("openSettings", { part });
}

/** Opens Voucher's App info, where Android hides "Allow restricted settings". */
export async function openAppInfo(): Promise<void> {
  if (inTauri) await device("openSettings", { part: "appInfo" });
}

/** Opens About phone, where tapping Build number shows Developer options. */
export async function openAboutPhone(): Promise<void> {
  if (inTauri) await device("openSettings", { part: "aboutPhone" });
}

/** Apps on this phone that could count as Focused time. */
export async function launchableApps(): Promise<{ package: string; label: string }[]> {
  if (!inTauri) {
    // A browser preview has no device to ask, so it shows a sample of apps.
    return [
      ["com.duolingo", "Duolingo"], ["org.zotero.android", "Zotero"], ["com.google.android.apps.docs.editors.docs", "Docs"],
      ["com.ichi2.anki", "AnkiDroid"], ["com.readermobile", "Readwise Reader"], ["com.flyersoft.moonreaderp", "Moon+ Reader Pro"],
      ["com.shortform.app", "Shortform"], ["com.overdrive.mobile.android.libby", "Libby"], ["com.hoopladigital.android", "Hoopla"],
      ["com.substack.app", "Substack"], ["org.wikipedia", "Wikipedia"], ["md.obsidian", "Obsidian"], ["com.pleco.chinesesystem", "Pleco"],
      ["com.instructure.candroid", "Canvas"], ["com.twitter.android", "X"], ["tv.danmaku.bili", "bilibili"], ["com.discord", "Discord"],
      ["com.linkedin.android", "LinkedIn"], ["com.brave.browser", "Brave"], ["com.desmos.calculator", "Desmos"],
    ].map(([pkg, label]) => ({ package: pkg, label }));
  }
  try {
    return await device<{ package: string; label: string }[]>("apps");
  } catch {
    return [];
  }
}

/** Windows: a program or shortcut chosen in Windows' file picker, as an app
 *  entry (a web app's shortcut gives the web app); null when cancelled.
 *  Rejects with a message when the file isn't a program. */
export async function pickProgram(): Promise<{ package: string; label: string; note?: string } | null> {
  if (!inTauri) return { package: "win:Fusion360.exe", label: "Fusion 360" };
  return device<{ package: string; label: string; note?: string } | null>("pickProgram");
}

/** The Ledger address this device uses, or null before setup. */
export async function connection(): Promise<string | null> {
  if (!inTauri) return new URLSearchParams(location.search).get("fresh") ? null : "http://sample-ledger:8787";
  return invoke<string | null>("connection");
}

/** The access code this device connects with, for setting up another
 *  device; null before setup or when the Ledger has none. */
export async function accessCode(): Promise<string | null> {
  if (!inTauri) return "VCHR-SAMP-LE00-CODE-0000";
  return invoke<string | null>("access_code");
}

/** Connects this device to a Ledger; returns its key's first characters. */
export async function connect(url: string, code: string): Promise<string> {
  if (!inTauri) return "AbCd1234";
  const start = await invoke<string>("connect", { url, code: code.trim() || null });
  forgetPremade(); // this Ledger may ship other lists than the last one
  goals.forget(); // and keeps its own goals
  return start;
}

/** What to switch on in Health Connect's prompt. Background access is needed
 *  (Voucher reads while closed), and past data lets the first sleep history
 *  reach back half a year. Both sit under Additional access, which the prompt
 *  folds away, so "Allow all" alone leaves Health Connect off. */
export const HEALTH_STEPS = "Allow all, then under Additional access turn on Access past data and Access data in the background.";

/** Asks for Health Connect access to workouts, steps, and sleep. */
export async function requestHealth(): Promise<boolean> {
  if (!inTauri) return true;
  try { return await device<boolean>("requestHealth"); } catch { return false; }
}

/** Whether this device has Health Connect access (never on Windows). A
 *  browser preview shows it missing, or granted with `?health=1`. */
export async function healthGranted(): Promise<boolean> {
  if (!inTauri) return typeof location !== "undefined" && new URLSearchParams(location.search).get("health") === "1";
  try { return await device<boolean>("healthGranted"); } catch { return false; }
}

/** Opens Health Connect's own page for Voucher, for when Android has stopped
 *  showing its prompt (after two refusals). */
export async function openHealthConnect(): Promise<void> {
  if (inTauri) await device("openSettings", { part: "healthConnect" });
}

/** This device's name for the Ledger, such as "SM-S928U-4f2a". */
export async function deviceId(): Promise<string> {
  if (!inTauri) return onWindows ? "sample-pc" : "sample-phone";
  try { return await device<string>("deviceId"); } catch { return "unknown-device"; }
}

/** What else Protection shows about this device: its name, and the Android
 *  permissions beside the protection parts (null on Windows, and `calendars`
 *  wherever calendars can't be read at all). */
export interface DeviceAccess { device: string; health: boolean | null; calendars: boolean | null; located: boolean | null }

const accessLook = newestLook(checkAccess);
/** The last look, for Protection to start from (see protectionNow). */
export const deviceAccessNow = accessLook.now;
/** Looks at this device's name and permissions. */
export const deviceAccess = accessLook.ask;
async function checkAccess(): Promise<DeviceAccess> {
  const [device, health, calendars, located] = await Promise.all([deviceId(), ...(onWindows ? [null, null, null] as const
    : [healthGranted(), deviceCalendars().then((c) => c?.granted ?? null), locationGranted()] as const)]);
  return { device, health, calendars, located };
}

/** An installed app's icon as a data URL, or null. Android draws it `size`
 *  pixels wide, or 152 without one; Windows always sends up to 64. */
export async function appIcon(pkg: string, size?: number): Promise<string | null> {
  if (!inTauri) return null;
  try { return await device<string>("appIcon", { pkg, size }); } catch { return null; }
}

/** Windows: a newer Voucher on the GitHub release, from the guard's
 *  check. Android updates through Obtainium, so it never has one. A browser
 *  shows one for `?update=0.1.1`, for screenshots. */
export async function availableUpdate(): Promise<{ version: string } | null> {
  if (!inTauri) {
    const version = new URLSearchParams(location.search).get("update");
    return version ? { version } : null;
  }
  try { return await device<{ version: string } | null>("update"); } catch { return null; }
}

/** Windows: has the guard look for a newer release now rather than at its
 *  hourly check. `current` is this version (null from an older guard), and
 *  `update` the newer one, or null when this is the latest. A browser
 *  answers from `?update=` after a moment, for screenshots. */
export async function checkUpdate(): Promise<{ current: string | null; update: { version: string } | null }> {
  if (!inTauri) {
    await new Promise((r) => setTimeout(r, 600));
    const version = new URLSearchParams(location.search).get("checked");
    return { current: "0.1.5", update: version ? { version } : null };
  }
  const r = await device<{ current: string | null; update: string | null }>("checkUpdate");
  return { current: r.current, update: r.update ? { version: r.update } : null };
}

/** Has the guard download, check, and install the update. It closes
 *  Voucher to install it and opens it again afterwards, with no
 *  administrator needed. Rejects with the reason if it can't. */
export async function installUpdate(): Promise<void> {
  if (inTauri) await device("installUpdate");
}

/** Running on Windows, where the guard service replaces Android's protection parts. */
export const onWindows = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");

/** The game entries blocklists offer first, this device's own first:
 *  Android blocks the apps it marks as games; Windows blocks programs in
 *  game launchers' install folders (GAME_FOLDERS in voucher-protocol). Blocklists
 *  are shared, so each device offers both. */
const mobileGames = { package: "category:game", label: "Every game on mobile", note: "Mobile · Any app marked as a game" };
const launcherGames = { package: "category:launcher-game", label: "Games in launchers", note: "Windows · Steam, Epic, GOG, Xbox, and other launchers" };
export const gameEntries = onWindows ? [launcherGames, mobileGames] : [mobileGames, launcherGames];

/** What each protection part is called and does on this platform. An optional part isn't needed to continue Setup. */
export function protectionParts(): { part: keyof Protection; name: string; what: string; optional?: boolean }[] {
  if (onWindows) {
    return [
      { part: "blocking", name: "Voucher guard", what: "A Windows service that closes paused programs and blocks sites. Installed with Voucher." },
    ];
  }
  return [
    { part: "blocking", name: "App and site blocking", what: "Pauses your Distractions, counts time on sites in Brave and Chrome, and stops Focused time when you put the phone down, unless a focus app is reading or playing to you. Turned on under Accessibility" },
    { part: "admin", name: "Uninstall protection", what: "Stops Voucher being uninstalled until you release this device" },
    { part: "usageAccess", name: "Usage access", what: "Counts focused time in your apps" },
    { part: "battery", name: "Keep running", what: "Stops Android pausing Voucher to save battery" },
    { part: "notifications", name: "Notifications", what: "Shows your Bank with an Unlock button, and the questions and Moments Voucher sends. Blocking works without them, and you can hide just Bank and Unlock in Android's settings", optional: true },
  ];
}

/** How to get a running Unlock into the status bar, for each thing that can
 *  keep it out. Only a nicety, so it never counts as missing protection. */
export const LIVE_STEPS: Record<NonNullable<Protection["live"]>, string> = {
  app: "Turn on Live Updates for Voucher.",
  samsung: "In Developer options, turn on Live notifications for all apps (under More settings on some phones). It covers every app, and some banking apps object to Developer options. No Developer options yet? Under Software information, tap Build number seven times.",
};

/** Which protection part is missing, most serious first, with what to say and do about it. */
export function missingProtection(guard: Protection | null) {
  if (!guard) return null;
  if (!guard.blocking && onWindows && guard.unconnected) return { level: "off", part: "blocking" as const, title: "Protection off",
    text: "The Voucher guard isn't connected to your Ledger, so blocking doesn't follow your Vouchers.",
    action: "Connect the guard" };
  if (!guard.blocking) return { level: "off", part: "blocking" as const, title: "Protection off",
    text: onWindows ? "The Voucher guard isn't running, so nothing is closed or blocked." : "Voucher's Accessibility switch is off, so nothing is paused.",
    action: onWindows ? "See how to fix it" : "Turn blocking on" };
  if (guard.unwritten?.length) return { level: "partial", part: "blocking" as const, title: "Protection partly on",
    text: `The Voucher guard couldn't change the site blocklist in ${guard.unwritten.join(", ").replace(/, ([^,]+)$/, guard.unwritten.length > 2 ? ", and $1" : " and $1")}, so sites there may be open or blocked when they shouldn't be. It keeps trying; if this stays, restart the PC.` };
  if (!guard.admin) return { level: "partial", part: "admin" as const, title: "Protection partly on",
    text: "Uninstall protection is off, so Voucher can be uninstalled.", action: "Turn uninstall protection on" };
  if (!guard.battery) return { level: "partial", part: "battery" as const, title: "Protection partly on",
    text: "Android may pause Voucher to save battery, and blocking stops while it does.", action: "Keep Voucher running" };
  if (!guard.usageAccess) return { level: "partial", part: "usageAccess" as const, title: "Protection partly on",
    text: "Usage access is off, so Focused time and Distraction minutes can't be measured.", action: "Turn usage access on" };
  return null;
}

/** The calendars on this device and whether Voucher may read them: Android
 *  only, null elsewhere (calendars are chosen on Android). The browser
 *  preview shows Android's sheet with sample calendars on `?calendars=pick`,
 *  and before access is given on `?calendars=ask`. */
export async function deviceCalendars(): Promise<DeviceCalendars | null> {
  if (!inTauri) {
    const p = new URLSearchParams(location.search).get("calendars");
    if (p === "ask") return { granted: false, calendars: [] };
    return p === "pick" ? { granted: true, calendars: (await import("$core/sampleExtra")).sampleDeviceCalendars() } : null;
  }
  try { return await device<DeviceCalendars | null>("calendars"); } catch { return null; }
}

/** Whether Plans can check in on this device: precise location is granted
 *  (Android only). A browser preview shows it granted with `?location=1`. */
export async function locationGranted(): Promise<boolean> {
  if (!inTauri) return typeof location !== "undefined" && new URLSearchParams(location.search).get("location") === "1";
  try { return await device<boolean>("locationGranted"); } catch { return false; }
}

/** Asks Android for precise location, for Plans check-ins; the answer comes later, so check again when the app is visible. */
export async function requestLocationAccess(): Promise<void> {
  if (inTauri) { try { await device("requestLocation"); } catch { /* not on this platform */ } }
}

/** Asks Android for calendar access; the answer comes later, so check deviceCalendars again when the app is visible. */
export async function requestCalendarAccess(): Promise<void> {
  if (inTauri) { try { await device("requestCalendar"); } catch { /* not on this platform */ } }
}
