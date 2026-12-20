// Every app's minutes on this device (or another), for Distraction time's All apps view,
// and where each app stands in the rules now. The Ledger keeps the minutes
// by package (GET /apps); the standing comes from today's settings, so an app
// takes its blocklist's color in every Day as soon as it's blocked.
import { ledger } from "$core/api";
import { samePackage } from "$core/blocklists";
import { shiftDay } from "$core/time";
import type { AppDays, Blocklist, Source } from "$core/types";
import { deviceId } from "./device";

type DeviceTime = Pick<AppDays, "days" | "apps" | "first">;
const NONE: DeviceTime = { days: {}, apps: {} };

class AppTime {
  /** Distraction time shows every app, not only Distractions. Kept while the app is open. */
  all = $state(false);
  /** What's been fetched, by device. */
  #of = $state.raw<Record<string, DeviceTime>>({});
  /** This device's id, once asked, and the one in view. */
  #mine = $state("");
  #shown = $state<string | null>(null);
  /** The devices with Days to show, by id. */
  devices = $state.raw<NonNullable<AppDays["devices"]>>({});
  /** The Ledger doesn't know /apps: it's older than this view. */
  tooOld = $state(false);
  /** The Day each device's month was last asked for on, so each is fetched once a Day; a failed one is asked for again. */
  #months = new Map<string, string>();

  /** The device in view: this one, until another is picked. */
  get id() { return this.#shown ?? this.#mine; }
  get mine() { return this.id === this.#mine; }
  get days() { return (this.#of[this.id] ?? NONE).days; }
  get apps() { return (this.#of[this.id] ?? NONE).apps; }
  get first() { return (this.#of[this.id] ?? NONE).first; }
  /** The months the Ledger has answered for, as in #months. */
  #answered = $state.raw<ReadonlySet<string>>(new Set());
  /** The Ledger has answered for all of `days`, so an empty list means no app time. */
  answered(days: string[]) { return this.tooOld || days.every((d) => this.#answered.has(this.#month(d))); }
  #month(day: string) { return `${this.#shown ?? ""} ${day.slice(0, 7)}-01`; }
  /** The device after the one in view, when there's another to show. This one is always among them, reporting or not, so there's a way back. */
  get next(): string | null {
    const ids = Object.keys({ ...this.devices, [this.#mine]: null });
    return ids.length > 1 ? ids[(ids.indexOf(this.id) + 1) % ids.length] : null;
  }
  show(id: string) { this.#shown = id === this.#mine ? null : id; }

  /** Fetches the months holding the Days from `from` to `to` that weren't fetched yet on `today`. */
  need(from: string, to: string, today: string) {
    for (let first = `${from.slice(0, 7)}-01`; first <= to; first = `${shiftDay(first, 31).slice(0, 7)}-01`) {
      const key = this.#month(first);
      if (this.#months.get(key) === today) continue;
      this.#months.set(key, today);
      this.fetch(first, shiftDay(`${shiftDay(first, 31).slice(0, 7)}-01`, -1))
        .then(() => (this.#answered = new Set(this.#answered).add(key)), () => this.#months.delete(key));
    }
  }
  async fetch(from: string, to: string) {
    const shown = this.#shown;
    this.#mine ||= await deviceId();
    const id = shown ?? this.#mine;
    try {
      const got = await ledger<AppDays>("GET", `/apps?device=${encodeURIComponent(id)}&from=${from}&to=${to}`);
      const had = this.#of[id] ?? NONE;
      this.#of = { ...this.#of, [id]: { days: { ...had.days, ...got.days }, apps: { ...had.apps, ...got.apps }, first: got.first } };
      this.devices = got.devices ?? {};
      if (this.#shown && !this.devices[this.#shown]) this.#shown = null;
      this.tooOld = false;
    } catch (e) {
      this.tooOld = String(e).includes("(404)");
      throw e;
    }
  }
}
export const appTime = new AppTime();

/** Browsers whose sites Voucher can block (Sites.kt's and sites.rs's BROWSERS): block their sites, not the browser. */
const BROWSERS = new Set(["com.android.chrome", "com.chrome.beta", "com.chrome.dev", "com.chrome.canary",
  "com.brave.browser", "com.brave.browser_beta", "com.brave.browser_nightly",
  "win:brave.exe", "win:chrome.exe", "win:msedge.exe", "win:firefox.exe"]);

/** How an app reads in All apps: its label, or for a Windows program whose
 *  name wasn't found ("win:foo.exe"), its file name without ".exe". */
export function appLabel(pkg: string, label = appTime.apps[pkg]?.label ?? pkg): string {
  if (label === pkg && pkg.startsWith("win:")) return pkg.slice(4).replace(/\.exe$/i, "");
  return label;
}

/** Where an app stands: on a blocklist, a Focused time app, or neither.
 *  `tag` is its word in the list; `color` its bars'; `browser`, one on no list. */
export type Standing = { id: string; name: string; color: string; tag: string; browser?: boolean };
export const FREE = "~free", FOCUS = "~focus";

/** The blocklist that blocks `pkg` as the device's Enforcer decides it, or Focused time, or neither. */
export function standingOf(pkg: string, game: boolean, blocklists: Record<string, Blocklist>, sources: Record<string, Source>): Standing {
  const isWin = pkg.startsWith("win:");
  const on = Object.entries(blocklists).filter(([, l]) => l.on);
  const naming = (entry: string) => on.find(([, l]) => l.apps.some((a) => a.on && samePackage(a.package, entry)));
  const list = naming(pkg) ?? (game ? naming(isWin ? "category:launcher-game" : "category:game") : undefined);
  if (list) return { id: list[0], name: list[1].name, color: list[1].color, tag: list[1].name };
  if (Object.values(sources).some((s) => s.on && s.kind === "focus" && s.packages.some((p) => samePackage(p, pkg)))) {
    return { id: FOCUS, name: "Focus", color: "var(--voucher-deep)", tag: "Focus" };
  }
  const browser = BROWSERS.has(isWin ? pkg.toLowerCase() : pkg);
  return { id: FREE, name: "Not blocked", color: "var(--other)", tag: browser ? "Browser" : "", browser };
}
