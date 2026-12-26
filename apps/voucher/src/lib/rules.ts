// Plain-language descriptions of the Ledger's settings changes.
import type { Pending, Settings, Status } from "$core/types";
import { siteName } from "$core/blocklists";
import { isSite, memberName, styleOf, unitOf } from "$core/sources";
import { minute } from "./minute.svelte";

/** "22:00:00" → minutes after midnight. */
export const minutesOf = (t: string) => Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5));
/** Minutes after midnight → "22:00:00". */
export const timeOf = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}:00`;
export const hhmm = (t: string) => t.slice(0, 5);

/** A source as Rules names it ("Reading", "Tasks"), never its id. */
const sourceName = (id: string) => styleOf(id).name;
/** "45 min", "30 task min", "15 zone min", "2,000 steps": a source's rate, with its unit. */
function rateOf(id: string, every: number, s: Settings): string {
  return `${every.toLocaleString("en-US")} ${unitOf(s.sources[id]?.kind ?? "focus")}`;
}

export function describe([change]: Pending, s: Settings): string {
  const [kind, v] = Object.entries(change)[0] as [string, any];
  switch (kind) {
    case "UnlockMinutes": return `Unlock length ${s.unlock_minutes} to ${v} min`;
    case "BankLimit": return `Bank limit ${s.bank_limit} to ${v}`;
    case "DailyGoal": return `Daily goal ${s.daily_goal} to ${v}`;
    case "Curfew": return `Curfew becomes ${hhmm(v.start)} to ${hhmm(v.end)}`;
    case "EarnInCurfew": return v ? "Work in Curfew earns" : "Work in Curfew earns nothing";
    case "Source": return v.on
      ? (s.sources[v.id]?.on ? `${sourceName(v.id)}: 1 Voucher per ${rateOf(v.id, v.every, s)}` : `${sourceName(v.id)} on, 1 Voucher per ${rateOf(v.id, v.every, s)}`)
      : `${sourceName(v.id)} off`;
    case "AddSource": return `New source: ${v.source.name || sourceName(v.id)}`;
    case "RenameSource": return `Rename ${sourceName(v.id)} to ${v.name}`;
    case "DeleteSource": return `Delete ${sourceName(v)}`;
    case "SourceApps": {
      // Only adding waits, so name what is being added.
      const had = s.sources[v.id]?.packages ?? [];
      const added = (v.packages as string[]).filter((p) => !had.includes(p)).map((p) => memberName(p, v.labels));
      if (added.length) return `${sourceName(v.id)} adds ${added.join(", ")}`;
      const sites = (v.packages as string[]).filter(isSite).length, apps = v.packages.length - sites;
      const count = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"}`;
      return `${sourceName(v.id)} counts ${count(apps, "app")}${sites ? ` and ${count(sites, "site")}` : ""}`;
    }
    case "MaxHeartRate": return `Maximum heart rate ${v}`;
    case "WorkoutHeartRate": return `Workout heart rate ${v}`;
    // Switching a list on, or adding an Allowed site, can wait too: an Allowed site opens something.
    case "BlocklistOn": return `${s.blocklists[v.id]?.name ?? v.id} blocklist ${v.on ? "on" : "off"}`;
    case "BlockApp": return `${v.app.label} ${v.app.on ? "blocked" : "off"} in ${s.blocklists[v.list]?.name ?? v.list}`;
    case "BlockSite": {
      const how = v.site.allowed ? (v.site.on ? "allowed" : "no longer allowed") : (v.site.on ? "blocked" : "off");
      return `${siteName(v.site.site)} ${how} in ${s.blocklists[v.list]?.name ?? v.list}`;
    }
    // An app by its name on the list, a maintained site list by its own ("Invidious instances"), never an id.
    case "RemoveApp": return `Remove ${s.blocklists[v.list]?.apps.find((a) => a.package === v.package)?.label ?? v.package.replace(/^win:/, "")} from ${s.blocklists[v.list]?.name ?? v.list}`;
    case "RemoveSite": return `Remove ${siteName(v.site)} from ${s.blocklists[v.list]?.name ?? v.list}`;
    case "ResetBlocklist": return `Reset ${s.blocklists[v]?.name ?? v}`;
    case "DeleteBlocklist": return `Delete ${s.blocklists[v]?.name ?? v}`;
    case "ReleaseDevice": return `Release ${v}`;
    case "SourceColor": return `${sourceName(v.id)} color`;
    case "BlocklistColor": return `${s.blocklists[v.id]?.name ?? v.id} color`;
    default: return kind;
  }
}

/** "Apply now" or "Apply at 06:00": when a confirmed change takes effect. In
 *  the grace period after setup, every change applies at once. */
export const applyLabel = (waits: boolean, status: Status) =>
  waits && !status.grace_until ? `Apply at ${hhmm(status.settings.morning_boundary)}` : "Apply now";

/** The value a pending change of `kind` will set, if one is waiting. */
export function pendingValue(pending: Pending[], kind: string): any {
  const found = [...pending].reverse().find(([c]) => kind in c);
  return found ? found[0][kind] : null;
}

/** "in 10 h 18 min" until a moment. Read on a page, it counts down by itself (minute.svelte.ts). */
export function until(at: string, now = minute.now): string {
  const mins = Math.max(0, Math.round((new Date(at).getTime() - now) / 60000));
  const h = Math.floor(mins / 60), m = mins % 60;
  return h ? `in ${h} h ${m} min` : `in ${m} min`;
}
