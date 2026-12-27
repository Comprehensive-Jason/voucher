// Every app's minutes on all your devices as one, for Distraction time's All
// apps view, and where each app stands in the rules now. The Ledger keeps the
// minutes by package and counts each moment on one device (GET /apps); the
// standing comes from today's settings, so an app takes its blocklist's color
// in every Day as soon as it's blocked. An app on both the phone and the PC
// has a package on each, joined here by name into one.
import { ledger } from "$core/api";
import { samePackage } from "$core/blocklists";
import { shiftDay } from "$core/time";
import type { AppDays, Blocklist, Source } from "$core/types";

/** One app in the list, by the first of its packages. */
export type App = { label: string; packages: { id: string; game: boolean; part: boolean }[] };

/** Names one app goes by on Windows and on Android. */
const SAME_NAME: Record<string, string> = { "google chrome": "chrome", "brave browser": "brave", "microsoft edge": "edge", "ankidroid": "anki" };
const onPc = (pkg: string) => /^(win|pwa):/.test(pkg);

/** Which app each package belongs to, by its first package: one on mobile and
 *  one on a PC with the same name are the same app. Two on the same side with
 *  one name (Google's Calendar and Samsung's) are different apps, so nothing
 *  by that name is joined. */
function joined(apps: AppDays["apps"]): Record<string, string> {
  const named = new Map<string, string[]>();
  for (const pkg of Object.keys(apps).sort((a, b) => Number(onPc(a)) - Number(onPc(b)) || a.localeCompare(b))) {
    const name = nameOf(pkg, apps[pkg].label).toLowerCase();
    const key = SAME_NAME[name] ?? name;
    named.set(key, [...(named.get(key) ?? []), pkg]);
  }
  return Object.fromEntries([...named.values()].flatMap((pkgs) => {
    const pair = pkgs.length === 2 && !onPc(pkgs[0]) && onPc(pkgs[1]);
    return pkgs.map((pkg) => [pkg, pair ? pkgs[0] : pkg]);
  }));
}

class AppTime {
  /** Distraction time shows every app, not only Distractions. Kept while the app is open. */
  all = $state(false);
  /** What's been fetched, by package. */
  #got = $state.raw<AppDays>({ days: {}, apps: {} });
  /** The Ledger can't answer for all devices: it's older than this view. */
  tooOld = $state(false);
  /** The Day each month (by its first Day) was last asked for on, so each is fetched once a Day; a failed one is asked for again.
   *  Another Ledger gets a map of its own (forget), which marks the last one's late answers. */
  #months = new Map<string, string>();
  /** The months the Ledger has answered for, as in #months. */
  #answered = $state.raw<ReadonlySet<string>>(new Set());

  #joined = $derived(joined(this.#got.apps));
  /** Each app, by its first package. */
  apps = $derived.by(() => {
    const out: Record<string, App> = {};
    for (const [pkg, id] of Object.entries(this.#joined)) {
      const { label, game = false, part = false } = this.#got.apps[pkg];
      (out[id] ??= { label: nameOf(pkg, label), packages: [] }).packages.push({ id: pkg, game, part });
    }
    return out;
  });
  /** By Day, then app: minutes per clock hour. */
  days = $derived.by(() => Object.fromEntries(Object.entries(this.#got.days).map(([day, packages]) => {
    const out: Record<string, number[]> = {};
    for (const [pkg, hours] of Object.entries(packages)) {
      const id = this.#joined[pkg] ?? pkg;
      out[id] = out[id] ? out[id].map((m, h) => m + hours[h]) : hours;
    }
    return [day, out];
  })));
  /** The first Day any device's minutes were kept for. */
  get first() { return this.#got.first; }
  /** The Ledger has answered for all of `days`, so an empty list means no app time. */
  answered(days: string[]) { return this.tooOld || days.every((d) => this.#answered.has(`${d.slice(0, 7)}-01`)); }

  /** Fetches the months holding the Days from `from` to `to` that weren't fetched yet on `today`. */
  need(from: string, to: string, today: string) {
    const months = this.#months;
    for (let first = `${from.slice(0, 7)}-01`; first <= to; first = `${shiftDay(first, 31).slice(0, 7)}-01`) {
      const month = first;
      if (months.get(month) === today) continue;
      months.set(month, today);
      this.fetch(month, shiftDay(`${shiftDay(month, 31).slice(0, 7)}-01`, -1))
        .then(() => { if (months === this.#months) this.#answered = new Set(this.#answered).add(month); }, () => months.delete(month));
    }
  }
  async fetch(from: string, to: string) {
    const months = this.#months;
    try {
      const got = await ledger<AppDays>("GET", `/apps?from=${from}&to=${to}`);
      if (months !== this.#months) return;
      this.#got = { days: { ...this.#got.days, ...got.days }, apps: { ...this.#got.apps, ...got.apps }, first: got.first };
      this.tooOld = false;
    } catch (e) {
      // One without All apps answers 404, and one that only knows single devices 400.
      if (months === this.#months) this.tooOld = /\((404|400)\)/.test(String(e));
      throw e;
    }
  }
  /** Starts over, for a newly connected Ledger. */
  forget() {
    this.#got = { days: {}, apps: {} };
    this.tooOld = false;
    this.#months = new Map();
    this.#answered = new Set();
  }
}
export const appTime = new AppTime();

/** Browsers whose sites Voucher can block (Sites.kt's and sites.rs's BROWSERS): block their sites, not the browser. */
const BROWSERS = new Set(["com.android.chrome", "com.chrome.beta", "com.chrome.dev", "com.chrome.canary",
  "com.brave.browser", "com.brave.browser_beta", "com.brave.browser_nightly",
  "win:brave.exe", "win:chrome.exe", "win:msedge.exe", "win:firefox.exe"]);

/** How an app reads in All apps: its label, or for a Windows program whose
 *  name wasn't found ("win:foo.exe"), its file name without ".exe". */
function nameOf(pkg: string, label: string): string {
  return label === pkg && pkg.startsWith("win:") ? pkg.slice(4).replace(/\.exe$/i, "") : label;
}

/** Where an app stands: on a blocklist, a Focused time app, a supported browser, or Other.
 *  `tag` is its word in the list; `color` its bars'; `open`, its packages Block would add to one. */
export type Standing = { id: string; name: string; color: string; tag: string; open: string[] };
export const FREE = "~free", BROWSER = "~browser", FOCUS = "~focus";

/** Where an app stands by its packages: the blocklist that blocks any of them, Focused time, a supported browser, or Other. */
export function standingOf(app: App, blocklists: Record<string, Blocklist>, sources: Record<string, Source>): Standing {
  const each = app.packages.map((p) => ({ ...p, at: packageStanding(p.id, p.game, blocklists, sources) }));
  const open = each.filter((p) => p.at.id === FREE && !p.part).map((p) => p.id);
  const at = each.find((p) => blocklists[p.at.id]) ?? each.find((p) => p.at.id === FOCUS) ?? each.find((p) => p.at.id === BROWSER) ?? each[0];
  return { ...at.at, open };
}

/** The blocklist that blocks `pkg` as the device's Enforcer decides it, Focused time, a supported browser, or Other. */
function packageStanding(pkg: string, game: boolean, blocklists: Record<string, Blocklist>, sources: Record<string, Source>): Omit<Standing, "open"> {
  const isWin = pkg.startsWith("win:");
  const on = Object.entries(blocklists).filter(([, l]) => l.on);
  const naming = (entry: string) => on.find(([, l]) => l.apps.some((a) => a.on && samePackage(a.package, entry)));
  const list = naming(pkg) ?? (game ? naming(isWin ? "category:launcher-game" : "category:game") : undefined);
  if (list) return { id: list[0], name: list[1].name, color: list[1].color, tag: list[1].name };
  if (Object.values(sources).some((s) => s.on && s.kind === "focus" && s.packages.some((p) => samePackage(p, pkg)))) {
    return { id: FOCUS, name: "Focus", color: "var(--voucher-deep)", tag: "Focus" };
  }
  if (BROWSERS.has(isWin ? pkg.toLowerCase() : pkg)) {
    return { id: BROWSER, name: "Browsers", color: "var(--browser)", tag: "Browser" };
  }
  return { id: FREE, name: "Not blocked", color: "var(--other)", tag: "" };
}
