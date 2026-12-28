// Sample Ledger replies for design checks in a plain browser, where there is
// no Tauri and no Ledger. Its task names are neutral.
import { swatch } from "./palette";
import { openedWith } from "./openedWith";
import { shiftDay } from "./time";
import type { AppDays, BlockedApp, Blocklist, DaySummary, DayTotal, Entry, SickDay, Source } from "./types";
import type { Goal, NewGoal } from "./goals";
import { hash, measuresRoute, SAMPLE_TODAY, sampleCalendarChoice, sampleExperimentMarkers, sampleOpenExperiments, withMeasures } from "./sampleExtra";

const app = (pkg: string, label: string, note: string | null = null, added = false) =>
  ({ package: pkg, label, note, on: true, added });
const site = (s: string, note: string | null = null, added = false, allowed = false) => ({ site: s, note, on: true, added, allowed });

const TODAY = SAMPLE_TODAY;

/** A setting from the page's address now (`?expired=1`), so a redirect drops
 *  it; $core/openedWith.ts has those that last. None outside a browser. */
const asked = (name: string) => (typeof location === "undefined" ? null : new URLSearchParams(location.search).get(name));

const earned = (time: string, task: string, title: string, day = TODAY): Entry =>
  ({ kind: "earned", at: `${day}T${time}:00-07:00`, task, title, kept: true });
const redeemed = (time: string, vouchers: number, day = TODAY): Entry =>
  ({ kind: "redeemed", at: `${day}T${time}:00-07:00`, tickets: vouchers, minutes: vouchers * 10 });

/** Minutes per clock hour for each app, from [hour, minutes] pairs. */
const usage = (apps: Record<string, [number, number][]>): Record<string, number[]> =>
  Object.fromEntries(Object.entries(apps).map(([app, pairs]) => {
    const hours = Array<number>(24).fill(0);
    for (const [h, m] of pairs) hours[h] = m;
    return [app, hours];
  }));

/** `?state=crowded`: Unlocks in neighboring hours and two-digit counts on
 *  outlined bars, to check that the Distraction time chart's numbers don't collide. */
const crowded = openedWith.get("state") === "crowded";
const crowdedUsage = usage({ YouTube: [[6, 4], [7, 9], [8, 18], [9, 2], [13, 1], [19, 1], [20, 8], [21, 16]], Reddit: [[8, 8], [14, 3], [19, 3], [21, 2]] });
const crowdedTears = [["06:10", 2], ["07:05", 2], ["08:15", 6], ["11:20", 1], ["13:40", 1], ["19:10", 6], ["20:05", 6], ["21:30", 2], ["22:10", 12]] as const;

const days: Record<string, DaySummary> = {
  [TODAY]: {
    day: TODAY, earned: 11, redeemed: 3, unlocked_minutes: 30, goal: 16, goal_met: false, goal_met_at: null,
    streak: 4, by_source: { tasks: 7, obsidian: 2, workout: 1, reading: 1 }, sources: [],
    usage: crowded ? crowdedUsage : usage({ Instagram: [[8, 6], [12, 9], [13, 4], [19, 12]], YouTube: [[12, 3], [20, 14]], "youtube.com": [[15, 7], [22, 4]], Reddit: [[16, 5]], "reddit.com": [[10, 3]], Chess: [[21, 8]] }),
    log: [
      ...(crowded ? crowdedTears.map(([t, n]) => redeemed(t, n)) : [redeemed("19:42", 2)]),
      earned("16:40", "todoist:1", "Weekly review"),
      earned("15:50", "reading:1", "30 min focused"),
      earned("15:20", "obsidian:2", "30 min focused"),
      earned("14:40", "workout:1", "Fitbod upper body"),
      earned("13:05", "clickup:1", "Draft the budget"),
      ...(crowded ? [] : [redeemed("12:10", 1)]),
      earned("11:32", "todoist:2", "Finish the problem set"),
      earned("11:05", "todoist:3", "Return library books"),
      earned("09:40", "obsidian:1", "30 min focused"),
      earned("08:30", "todoist:4", "Stretch 10 min"),
      earned("08:10", "todoist:5", "Make bed"),
      earned("07:20", "todoist:6", "Water the plants"),
    ],
  },
  "2026-10-06": {
    day: "2026-10-06", earned: openedWith.get("state") === "streaklost" ? 9 : 17, redeemed: 4, unlocked_minutes: 40, goal: 16, goal_met: openedWith.get("state") !== "streaklost",
    goal_met_at: "2026-10-06T17:30:00-07:00", streak: 4, by_source: { tasks: 11, obsidian: 3, workout: 1, reading: 2 }, sources: [],
    usage: usage({ Instagram: [[9, 4], [12, 10], [16, 8], [21, 9]], YouTube: [[16, 12], [21, 6]], Reddit: [[12, 6]], Words: [[13, 5]] }),
    log: [
      redeemed("21:10", 1, "2026-10-06"),
      earned("19:05", "obsidian:3", "30 min focused", "2026-10-06"),
      earned("17:30", "todoist:7", "Submit lab report", "2026-10-06"),
      redeemed("16:15", 2, "2026-10-06"),
      earned("15:00", "workout:2", "Fitbod legs", "2026-10-06"),
      earned("13:40", "reading:2", "30 min focused", "2026-10-06"),
      redeemed("12:20", 1, "2026-10-06"),
      earned("11:10", "todoist:8", "Clean the kitchen", "2026-10-06"),
      earned("10:05", "chinese:1", "30 min focused", "2026-10-06"),
      earned("09:00", "todoist:9", "Plan the week", "2026-10-06"),
      earned("08:10", "todoist:10", "Make bed", "2026-10-06"),
    ],
  },
};

/** Sick Days: three in the history, one of them with another Marker, and
 *  today with `?state=sick`. Marking one in the preview adds to them. */
const sickOn = (day: string): SickDay => ({ marked_at: `${day}T09:10:00-07:00`, marked_on: day, undo_from: `${shiftDay(day, 1)}T06:00:00-07:00` });
let sickDays: Record<string, SickDay> = Object.fromEntries(
  ["2026-08-12", "2026-09-17", "2026-09-18", ...(openedWith.get("state") === "sick" ? [TODAY] : [])].map((d) => [d, sickOn(d)]));
/** `?state=sickover`: too many torn today to mark it. */
if (openedWith.get("state") === "sickover") days[TODAY].redeemed = 9;
export const sampleSickMost = () => settings.sick_day_vouchers;
/** How many today's sick Day can still tear; null unless it is one. */
export const sampleSickLeft = () => (sickDays[TODAY] ? Math.max(0, settings.sick_day_vouchers - days[TODAY].redeemed) : null);

/** Sample Markers: one by hand, two from rule changes, and the sick Days'. */
let markers = [
  ...Object.keys(sickDays).map((d) => ({ at: `${d}T09:10:00-07:00`, text: "Sick", rule: false })),
  { at: "2026-09-18T12:00:00-07:00", text: "Travel", rule: false },
  { at: "2026-08-24T09:00:00-07:00", text: "Fall term starts", rule: false },
  { at: "2026-09-14T10:12:00-07:00", text: "Daily goal 16", rule: true },
  { at: "2026-10-02T21:30:00-07:00", text: "Instagram blocked in Social; Curfew 22:00 to 06:00", rule: true },
];

function blankDay(day: string): DaySummary {
  return { day, earned: 16, redeemed: 6, unlocked_minutes: 60, goal: 16, goal_met: true, goal_met_at: null,
    streak: 4, by_source: {}, log: [], sources: [] };
}

// How strongly the sample's good-Day links show (see history).
const LIFT_MIN = 12, LIFT_SHARE = 0.12, LIFT_MID = 2, LONG_P = 0.3, LONG_MIN = 75;

function history(n: number): DayTotal[] {
  const out: DayTotal[] = [];
  const end = new Date(`${TODAY}T12:00:00Z`);
  // A fixed pseudo-random pattern, so screenshots are stable.
  let seed = 7;
  let afterWorkout = false;
  /** Yesterday's Vouchers by source, and whether it was busy (9 or more earned). */
  let yesterday: Record<string, number> = {}, afterBusy = false;
  for (let back = n - 1; back >= 0; back--) {
    const d = new Date(end.getTime() - back * 86_400_000).toISOString().slice(0, 10);
    seed = (seed * 9301 + 49297) % 233280;
    const earned = back === 0 ? 11 : Math.floor((seed / 233280) * 22);
    // A plausible split by source, for the Week and Month views. Each source
    // keeps its own Days (a hash of the date, so any span agrees), with a few
    // links for What goes with a good Day to find: Chinese and Reading come
    // more often the Day after a Workout, Obsidian mostly on busy Days, and
    // Tasks take what's left.
    const h = (salt: number) => hash(d, salt - 101);
    const want: [string, number][] = [
      ["workout", h(1) < 0.42 ? 1 + (h(2) < 0.3 ? 1 : 0) : 0],
      ["chinese", h(3) < (afterWorkout ? 0.85 : 0.35) ? 1 + Math.floor(h(4) * 3) : 0],
      ["reading", h(5) < 0.6 ? 1 + Math.floor(h(6) * 2) + (afterWorkout ? 1 : 0) : 0],
      ["obsidian", h(7) < (earned >= 9 ? 0.75 : 0.2) ? 1 + Math.floor(h(8) * 3) : 0],
    ];
    const by_source: Record<string, number> = {};
    let left = earned;
    for (const [id, want_] of want) { const n = Math.min(left, want_); if (n) by_source[id] = n; left -= n; }
    if (left) by_source.tasks = left;
    afterWorkout = !!by_source.workout;
    // Distraction minutes that drift down as earning climbs, around what was unlocked.
    const unlocked = Math.floor(earned / 3) * 10;
    const spent = Math.max(0, unlocked + ((seed % 23) - 9));
    const used: Record<string, number> = {};
    if (spent) { used.Instagram = Math.round(spent * 0.45); used.YouTube = Math.round(spent * 0.3); used.Reddit = spent - used.Instagram - used.YouTube; }
    // Earnings spread over the hours, busiest mid-morning, and the first tear around midday.
    const hours = Array<number>(24).fill(0);
    for (let i = 0; i < earned; i++) hours[[8, 9, 10, 10, 11, 13, 14, 15, 16, 19, 20, 21][(i * 7 + seed) % 12]]++;
    const redeemed = Math.floor(earned / 3);
    const tearAt = 10 + ((seed >> 3) % 5), tearMin = (seed >> 5) % 60;
    const first_tear = redeemed ? `${d}T${String(tearAt).padStart(2, "0")}:${String(tearMin).padStart(2, "0")}:00-07:00` : null;
    // Each source keeps to its own hours: reading mornings, Chinese after lunch, Obsidian evenings.
    const home: Record<string, number[]> = { tasks: [9, 10, 11, 14, 15, 16], obsidian: [19, 20, 21], reading: [8, 9, 10], workout: [7, 17], chinese: [13, 14] };
    const source_hours: Record<string, number[]> = {};
    for (const [id, n] of Object.entries(by_source)) {
      const h = Array<number>(24).fill(0);
      for (let i = 0; i < n; i++) h[home[id]?.[(i + seed) % home[id].length] ?? 12]++;
      source_hours[id] = h;
    }
    // Focus stretches that lengthen over the half year, and blocked opens most
    // often walked away from. For What goes with a good Day: a Workout Day,
    // the Day after one, a busy Day, and the Day after a busy one each go with
    // a slightly longer longest stretch and a few more opens walked away
    // from; the Day after Reading now and then brings a long one.
    const grow = 1 - back / n;
    const lift = (by_source.workout ? 1 : 0) + (yesterday.workout ? 1 : 0) + (earned >= 9 ? 1 : 0) + (afterBusy ? 1 : 0);
    const stretches = Array.from({ length: 2 + (seed % 4) }, (_, i) => Math.round(8 + grow * 25 + ((seed >> (i + 2)) % 30)));
    const top = stretches.indexOf(Math.max(...stretches));
    stretches[top] = Math.max(5, stretches[top] + LIFT_MIN * (lift - LIFT_MID) + (yesterday.reading && h(11) < LONG_P ? LONG_MIN : 0));
    const opens = 3 + (seed % 9), walked = Math.min(opens, Math.round(opens * (0.5 + grow * 0.35 + LIFT_SHARE * (lift - LIFT_MID))));
    yesterday = by_source;
    afterBusy = earned >= 9;
    // Answers to the Curfew question on most Days, a few reasons, and a silent afternoon now and then.
    const verdict = seed % 5 === 0 ? null : earned >= 16 ? (seed % 7 === 0 ? "mostly" : "yes") : earned >= 10 ? (seed % 3 ? "mostly" : "yes") : "no";
    const reasons: [number, string][] = redeemed ? [[tearAt, ["bored", "avoiding a task", "tired", "anxious", "habit"][seed % 5]]] : [];
    const silent: Record<string, number[]> = {};
    if (seed % 11 === 0) { const h = Array<number>(24).fill(0); h[14] = 60; h[15] = 35; silent.phone = h; }
    const reported = back < 150;
    out.push({ day: d, sick: !!sickDays[d], earned, redeemed, goal_met: earned >= 16, by_source, unlocked_minutes: unlocked, used: reported ? used : {}, goal: 16, hours, first_tear, tears: redeemed ? Math.max(1, Math.round(redeemed / 2)) : 0, source_hours, stretches, opens, walked,
      reported, verdict: back === 0 ? null : verdict as DayTotal["verdict"], reasons, silent });
  }
  return out;
}

type SampleApp = [pkg: string, label: string, hours: [number, number][], game?: boolean, part?: boolean];
/** Every app's minutes (GET /apps), for the All apps view: a few apps with
 *  their own hours, a bit different each Day. */
const SAMPLE_APPS: SampleApp[] = [
  ["com.android.chrome", "Chrome", [[9, 18], [11, 12], [14, 20], [17, 25], [22, 34]]],
  ["md.obsidian", "Obsidian", [[8, 14], [10, 22], [15, 18]]],
  ["com.discord", "Discord", [[13, 9], [22, 18], [23, 14]]],
  ["com.google.android.youtube", "YouTube", [[12, 3], [20, 24]]],
  ["com.ichi2.anki", "AnkiDroid", [[7, 12], [21, 13]]],
  ["com.readermobile", "Readwise Reader", [[8, 10], [10, 21]]],
  ["com.slack", "Slack", [[9, 8], [16, 11]]],
  ["com.instagram.android", "Instagram", [[12, 9], [19, 12]]],
  ["com.example.sudoku", "Sudoku", [[21, 8]], true],
  ["com.google.android.apps.maps", "Maps", [[18, 14]]],
  ["com.android.settings", "Settings", [[7, 2]]],
];
const SAMPLE_PC_APPS: SampleApp[] = [
  ["win:brave.exe", "Brave", [[9, 24], [11, 16], [14, 28], [20, 22]]],
  ["win:obsidian.exe", "Obsidian", [[8, 20], [10, 32], [15, 26]]],
  ["win:code.exe", "Visual Studio Code", [[13, 35], [16, 40]]],
  ["win:discord.exe", "Discord", [[12, 12], [21, 18], [22, 15]]],
  ["win:hades.exe", "Hades", [[20, 18], [21, 12]], true],
  ["win:steam.exe", "Steam", [[20, 6]]],
  ["win:explorer.exe", "Windows Explorer", [[9, 3], [14, 2]], false, true],
];
function sampleApps(list: SampleApp[], earliest: string, from: string, to: string): AppDays {
  const out: AppDays = { days: {}, apps: {} };
  for (const [pkg, label, , game, part] of list) {
    out.apps[pkg] = { label, ...(game ? { game } : {}), ...(part ? { part } : {}) };
  }
  for (let d = from < earliest ? earliest : from; d <= to && d <= TODAY; d = shiftDay(d, 1)) {
    const seed = [...d].reduce((n, c) => (n * 31 + c.charCodeAt(0)) % 9973, 7);
    out.days[d] = Object.fromEntries(list.filter((_, i) => d === TODAY || (seed + i) % 5).map(([pkg, , pairs], i) => {
      const hours = Array<number>(24).fill(0);
      for (const [h, m] of pairs) hours[(h + (d === TODAY ? 0 : (seed >> i) % 2)) % 24] = d === TODAY ? m : Math.round(m * (0.5 + ((seed >> i) % 7) / 6));
      return [pkg, hours];
    }));
  }
  return out;
}

const settings = {
  time_zone: "America/Los_Angeles", bank_limit: 24, unlock_minutes: 10,
  curfew_start: "22:00:00", curfew_end: "06:00:00", morning_boundary: "06:00:00", daily_goal: 16, sick_day_vouchers: 6,
  sources: {
    tasks: { name: "Tasks", kind: "tasks", on: true, every: 30, packages: ["todoist", "clickup"], labels: { todoist: "Todoist", clickup: "ClickUp" } },
    workout: { name: "Workout", kind: "workout", on: true, every: 15, packages: [] },
    obsidian: { name: "Obsidian", kind: "focus", on: true, every: 30, packages: ["md.obsidian", "win:Obsidian.exe"],
      labels: { "md.obsidian": "Obsidian", "win:Obsidian.exe": "Obsidian for Windows" } },
    reading: { name: "Reading", kind: "focus", on: true, every: 30, packages: ["com.readermobile", "com.flyersoft.moonreaderp", "com.shortform.app", "site:readwise.io"],
      labels: { "com.readermobile": "Readwise Reader", "com.flyersoft.moonreaderp": "Moon+ Reader Pro", "com.shortform.app": "Shortform", "site:readwise.io": "readwise.io" } },
    chinese: { name: "Chinese", kind: "focus", on: true, every: 30, packages: ["com.pleco.chinesesystem", "com.duolingo"], color: swatch("Light olive"),
      labels: { "com.pleco.chinesesystem": "Pleco", "com.duolingo": "Duolingo" } },
    anki: { name: "Anki", kind: "focus", on: false, every: 30, packages: ["com.ichi2.anki"], labels: { "com.ichi2.anki": "AnkiDroid" } },
    steps: { name: "Steps", kind: "steps", on: true, every: 2000, packages: [] },
    plans: { name: "Showing up", kind: "plans", on: true, every: 30, packages: ["cal:sample@example.com|Plans"], labels: { "cal:sample@example.com|Plans": "Plans" } },
  } as Record<string, Source>,
  blocklists: {
    instagram: { name: "Instagram", color: swatch("Rose"), premade: true, on: true,
      apps: [app("com.instagram.android", "Instagram")], sites: [site("instagram.com", "All subdomains")] },
    youtube: { name: "YouTube", color: swatch("Deep rose"), premade: true, on: true,
      apps: [app("com.google.android.youtube", "YouTube"), app("org.schabi.newpipe", "NewPipe", "Alternative viewer"),
        app("com.github.libretube", "LibreTube", "Alternative viewer")],
      sites: [site("youtube.com", "All subdomains"), site("youtu.be"), site("search:youtube", "Google, DuckDuckGo, and Yahoo, on Android"),
        site("list:invidious", "Known public instances, kept up to date"), site("list:piped", "Known public instances, kept up to date"),
        site("music.youtube.com", "YouTube Music", false, true)] },
    reddit: { name: "Reddit", color: swatch("Orange"), premade: true, on: true,
      apps: [app("com.reddit.frontpage", "Reddit")], sites: [site("reddit.com", "All subdomains")] },
    games: { name: "Games", color: swatch("Purple"), premade: false, on: true,
      apps: [app("category:game", "Every game on mobile", "Apps marked as games"), app("category:launcher-game", "Games in launchers", "Steam, Epic, GOG, Xbox, and other launchers"),
        app("win:steam.exe", "Steam", "Windows"), app("com.example.chess", "Chess", null, true), app("com.example.puzzle", "Puzzle", null, true),
        app("com.example.cards", "Cards", null, true), app("com.example.words", "Words", null, true)], sites: [] },
  } as Record<string, Blocklist>,
  released_devices: [] as string[],
};
/** The next 06:00 in Los Angeles (13:00 UTC while on daylight time). */
function nextMorning(): string {
  // 06:00 in Los Angeles: 13:00 UTC in summer time, 14:00 in winter, worked
  // out on the day it falls (so the night of a clock change gets it right).
  const hourThere = (d: Date) => Number(new Intl.DateTimeFormat("en-GB", { hour: "2-digit", hourCycle: "h23", timeZone: "America/Los_Angeles" }).format(d));
  for (const ahead of [0, 1, 2]) {
    for (const h of [13, 14]) {
      const d = new Date();
      d.setUTCDate(d.getUTCDate() + ahead);
      d.setUTCHours(h, 0, 0, 0);
      if (hourThere(d) === 6 && d.getTime() > Date.now()) return d.toISOString();
    }
  }
  return new Date(Date.now() + 86_400_000).toISOString();
}
let pending: [Record<string, unknown>, string][] = [[{ UnlockMinutes: 15 }, nextMorning()]];

/** Sample goals besides the Daily goal (GET /goals lists that first, from
 *  the setting): something of each kind for the Goals card and Insights.
 *  `?goals=none` has none. */
let goals: Goal[] = openedWith.get("goals") === "none" ? [] : [
  { id: "g1", measure: "asleep", direction: "at_least", target: 360, period: "day", daily: false, created_at: "2026-08-03T09:00:00-07:00" },
  { id: "g2", measure: "source:tasks", direction: "at_least", target: 6, period: "day", daily: false, created_at: "2026-08-03T09:00:00-07:00" },
  { id: "g4", measure: "source_days:workout", direction: "at_least", target: 3, period: "week", daily: false, created_at: "2026-08-17T08:00:00-07:00" },
  { id: "g5", measure: "distraction", direction: "at_most", target: 300, period: "week", daily: false, created_at: "2026-09-01T08:00:00-07:00" },
  { id: "g6", measure: "focus", direction: "at_least", target: 90, period: "day", daily: false, created_at: "2026-09-14T08:00:00-07:00" },
  // A sleep target (in bed by 00:00, up by 08:00), as copied from a health app.
  { id: "g7", measure: "bedtime", direction: "at_most", target: 0, period: "day", daily: false, created_at: "2026-08-10T21:00:00-07:00" },
  { id: "g8", measure: "wake", direction: "at_most", target: 480, period: "day", daily: false, created_at: "2026-08-10T21:00:00-07:00" },
];
let goalIds = 8;

/** GET /goals: the Daily goal from the setting, with a change waiting, then the rest. */
function goalList(): Goal[] {
  const waiting = pending.find(([c]) => "DailyGoal" in c);
  return [{ id: "daily", measure: "vouchers", direction: "at_least", target: settings.daily_goal, period: "day", daily: true,
    pending: waiting ? { target: Number(waiting[0].DailyGoal), at: waiting[1] } : null }, ...goals];
}

export function sampleLedger(method: string, path: string, body: unknown): unknown {
  const [route, query = ""] = path.split("?");
  const params = new URLSearchParams(query);
  // Sleep and calendar load ($core/sampleExtra.ts).
  const measured = measuresRoute(method, route, body);
  if (measured !== undefined) return measured;
  if (route === "/status") {
    const expired = asked("expired");
    return { bank: 9, curfew_active: false, unlock: null, settings: JSON.parse(JSON.stringify(settings)), pending, today: withMeasures([days[TODAY]])[0],
      source_errors: expired ? { [expired]: "sign-in expired" } : {},
      setup_complete: !asked("fresh"),
      sick_day_vouchers: settings.sick_day_vouchers, sick_left: sampleSickLeft(),
      first_day: "2026-06-29", log_first_day: "2026-06-29",
      grace_until: asked("grace") ? "2026-10-11T13:00:00Z" : null,
      blocked: { apps: [], sites: [], allowed_sites: [] }, calendars: sampleCalendarChoice(), experiments: sampleOpenExperiments() };
  }
  // A premade list as shipped: the sample's own, less what was added to it.
  if (route === "/premade") {
    const list = settings.blocklists[params.get("id") ?? ""];
    if (!list?.premade) throw new Error("The Ledger refused this (404)");
    // The sample's YouTube list predates Google sign-in's Allowed site, as
    // Ledgers made before 2026-12-11 do, so Reset has something to add.
    const extra = params.get("id") === "youtube" ? [site("accounts.youtube.com", "Google sign-in", false, true)] : [];
    return { ...list, apps: list.apps.filter((a) => !a.added).map((a) => ({ ...a, on: true })),
      sites: [...list.sites.filter((s) => !s.added).map((s) => ({ ...s, on: true })), ...extra] };
  }
  if (route === "/goals") return goalList();
  if (route === "/goal" && method === "POST") {
    const b = body as NewGoal;
    if (b.id === "daily") throw new Error("The Ledger refused this (409)");
    if (b.id) goals = goals.map((g) => (g.id === b.id ? { ...g, ...b, id: g.id } : g));
    else goals = [...goals, { ...b, id: `g${++goalIds}`, daily: false, created_at: new Date().toISOString() }];
    return goalList();
  }
  if (route === "/goal/remove" && method === "POST") {
    goals = goals.filter((g) => g.id !== (body as { id: string }).id);
    return goalList();
  }
  if (route === "/day") {
    const d = params.get("date") ?? TODAY;
    return { ...withMeasures([days[d] ?? blankDay(d)])[0], sick: sickDays[d] ?? null };
  }
  // ?history=N in the page's address serves N Days whatever is asked: a short
  // one for empty states, a long one for What goes with a good Day.
  if (route === "/history") return withMeasures(history(Number(asked("history") ?? params.get("days") ?? 84)));
  if (route === "/apps") {
    // The PC has a shorter history than the phone.
    const { from, to } = Object.fromEntries(params), first = "2026-06-20";
    const phone = sampleApps(SAMPLE_APPS, first, from, to), pc = sampleApps(SAMPLE_PC_APPS, "2026-09-10", from, to);
    for (const [d, apps] of Object.entries(pc.days)) {
      const left = Array.from({ length: 24 }, (_, h) => 60 - Object.values(phone.days[d]).reduce((n, hours) => n + hours[h], 0));
      for (const [pkg, hours] of Object.entries(apps)) {
        phone.days[d][pkg] = hours.map((m, h) => { const kept = Math.max(0, Math.min(m, left[h])); left[h] -= kept; return kept; });
      }
    }
    return { apps: { ...phone.apps, ...pc.apps }, first, days: phone.days };
  }
  if (route === "/markers") return [...markers, ...sampleExperimentMarkers()].sort((a, c) => a.at.localeCompare(c.at));
  if (route === "/marker" && method === "POST") {
    const b = body as { text: string; at?: string };
    markers = [...markers, { at: b.at ?? new Date().toISOString(), text: b.text, rule: false }].sort((a, c) => a.at.localeCompare(c.at));
    return markers.at(-1);
  }
  if (route === "/marker/remove") { markers = markers.filter((m) => m.rule || m.at !== params.get("at")); return markers; }
  if (route === "/sick" && method === "POST") {
    const b = body as { day: string; sick: boolean };
    if (!b.sick) sickDays = Object.fromEntries(Object.entries(sickDays).filter(([d]) => d !== b.day));
    else if ((days[b.day]?.redeemed ?? 0) > settings.sick_day_vouchers) throw new Error("The Ledger refused this (409)");
    else sickDays = { ...sickDays, [b.day]: sickDays[b.day] ?? { ...sickOn(b.day), marked_on: TODAY, undo_from: nextMorning() } };
    return sickDays[b.day] ?? null;
  }
  if (route === "/verdict" || route === "/reason") return { message: "kept" };
  if (route === "/export/days.csv") return "day,goal,earned\n2026-10-07,16,11\n";
  if (route === "/export.json") return { days: history(30), markers };
  if (route === "/cancel") {
    const index = Number(params.get("index"));
    // Named with the change too, only that change goes, as on the Ledger.
    if (body != null && JSON.stringify(pending[index]?.[0]) !== JSON.stringify(body)) throw new Error("that change isn't waiting there any more");
    pending = pending.filter((_, i) => i !== index);
    return sampleLedger("GET", "/status", null);
  }
  if (route === "/setup") return sampleLedger("GET", "/status", null);
  if (route === "/token") return { message: "saved; it is used from the next check" };
  if (route === "/change" && method === "POST") {
    // Colours apply at once, as on the Ledger.
    const b = body as { SourceColor?: { id: string; color: string | null }; BlocklistColor?: { id: string; color: string } };
    if (b.SourceColor) {
      const s = settings.sources[b.SourceColor.id] as { color?: string };
      if (s) { if (b.SourceColor.color) s.color = b.SourceColor.color; else delete s.color; }
      return "Now";
    }
    if (b.BlocklistColor) {
      const l = settings.blocklists[b.BlocklistColor.id];
      if (l) l.color = b.BlocklistColor.color;
      return "Now";
    }
    // Blocking more applies at once too.
    const t = body as { BlockApp?: { list: string; app: BlockedApp }; NewBlocklist?: { id: string; list: Blocklist } };
    if (t.BlockApp?.app.on) {
      const { list, app } = t.BlockApp;
      settings.blocklists[list].apps = [...settings.blocklists[list].apps.filter((a) => a.package !== app.package), app];
      return "Now";
    }
    if (t.NewBlocklist) { settings.blocklists[t.NewBlocklist.id] = t.NewBlocklist.list; return "Now"; }
    // Renaming, deleting, and taking apps out are never Loosenings.
    const c = body as { RenameSource?: { id: string; name: string }; DeleteSource?: string; SourceApps?: { id: string; packages: string[]; labels?: Record<string, string> } };
    if (c.RenameSource) { settings.sources[c.RenameSource.id].name = c.RenameSource.name; return "Now"; }
    if (c.DeleteSource) { delete settings.sources[c.DeleteSource]; return "Now"; }
    // A newer change replaces one still waiting for the same setting, and
    // goes last, as on the Ledger; a new source edited before it starts keeps its place.
    const key = settingOf(body as Record<string, unknown>);
    const place = (body as { AddSource?: unknown }).AddSource ? pending.findIndex(([c]) => settingOf(c) === key) : -1;
    if (place >= 0) { pending = pending.with(place, [body as Record<string, unknown>, nextMorning()]); return { At: nextMorning() }; }
    pending = pending.filter(([c]) => settingOf(c) !== key);
    const most = (body as { SickDayVouchers?: number }).SickDayVouchers;
    if (most !== undefined && most <= settings.sick_day_vouchers) { settings.sick_day_vouchers = most; return "Now"; }
    const group = c.SourceApps && settings.sources[c.SourceApps.id];
    if (group && c.SourceApps!.packages.every((p) => group.packages.includes(p))) {
      group.packages = c.SourceApps!.packages;
      return "Now";
    }
    // A list that also takes running members out takes them out now, and waits whole.
    if (group) group.packages = group.packages.filter((p) => c.SourceApps!.packages.includes(p));
    pending = [...pending, [body as Record<string, unknown>, nextMorning()]];
    return { At: nextMorning() };
  }
  throw new Error(`no sample for ${method} ${path}`);
}

/** Roughly what the Ledger's same_setting compares: the kind of change and what it's for. */
function settingOf(change: Record<string, unknown>): string {
  const [kind, v] = Object.entries(change)[0] as [string, any];
  if (typeof v !== "object" || v === null) return typeof v === "string" ? `${kind} ${v}` : kind;
  return `${kind} ${v.id ?? v.list ?? ""} ${v.package ?? v.app?.package ?? v.site?.site ?? (typeof v.site === "string" ? v.site : "")}`;
}
