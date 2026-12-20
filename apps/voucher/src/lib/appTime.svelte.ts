// Every app's minutes on this device, for Distraction time's All apps view,
// and where each app stands in the rules now. The Ledger keeps the minutes
// by package (GET /apps); the standing comes from today's settings, so an app
// takes its blocklist's color in every Day as soon as it's blocked.
import { ledger } from "$core/api";
import { shiftDay } from "$core/time";
import type { AppDays, Blocklist, Source } from "$core/types";
import { deviceId, launchableApps } from "./device";

class AppTime {
  days = $state.raw<AppDays["days"]>({});
  apps = $state.raw<AppDays["apps"]>({});
  /** Apps this device can open, and so can block: not Voucher itself, or parts of Android with no icon. */
  installed = $state.raw<Set<string>>(new Set());
  /** The Day each month was last asked for on, so each is fetched once a Day; a failed one is asked for again. */
  #months = new Map<string, string>();

  /** Fetches the months holding the Days from `from` to `to` that weren't fetched yet on `today`. */
  need(from: string, to: string, today: string) {
    for (let first = `${from.slice(0, 7)}-01`; first <= to; first = `${shiftDay(first, 31).slice(0, 7)}-01`) {
      if (this.#months.get(first) === today) continue;
      this.#months.set(first, today);
      this.fetch(first, shiftDay(`${shiftDay(first, 31).slice(0, 7)}-01`, -1)).catch(() => this.#months.delete(first));
    }
  }
  /** Looks again at which apps are installed. An empty list is a lookup that failed, so the last one stays. */
  async look() {
    const list = await launchableApps();
    if (list.length) this.installed = new Set(list.map((a) => a.package));
  }
  async fetch(from: string, to: string) {
    const got = await ledger<AppDays>("GET", `/apps?device=${await deviceId()}&from=${from}&to=${to}`);
    this.apps = { ...this.apps, ...got.apps };
    this.days = { ...this.days, ...got.days };
  }
}
export const appTime = new AppTime();

/** Browsers whose sites Voucher can block (Sites.kt's BROWSERS): block their sites, not the browser. */
const BROWSERS = new Set(["com.android.chrome", "com.chrome.beta", "com.chrome.dev", "com.chrome.canary",
  "com.brave.browser", "com.brave.browser_beta", "com.brave.browser_nightly"]);

/** Where an app stands: on a blocklist, a Focused time app, or neither.
 *  `tag` is its word in the list; `color` its bars'. */
export type Standing = { id: string; name: string; color: string; tag: string };
export const FREE = "~free", FOCUS = "~focus";

/** The blocklist that blocks `pkg` as Android's Enforcer decides it, or Focused time, or neither. */
export function standingOf(pkg: string, game: boolean, blocklists: Record<string, Blocklist>, sources: Record<string, Source>): Standing {
  const on = Object.entries(blocklists).filter(([, l]) => l.on);
  const naming = (entry: string) => on.find(([, l]) => l.apps.some((a) => a.on && a.package === entry));
  const list = naming(pkg) ?? (game ? naming("category:game") : undefined);
  if (list) return { id: list[0], name: list[1].name, color: list[1].color, tag: list[1].name };
  if (Object.values(sources).some((s) => s.on && s.kind === "focus" && s.packages.includes(pkg))) {
    return { id: FOCUS, name: "Focus", color: "var(--voucher-deep)", tag: "Focus" };
  }
  return { id: FREE, name: "Not blocked", color: "var(--other)", tag: BROWSERS.has(pkg) ? "Browser" : "" };
}
