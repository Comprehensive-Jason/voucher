// Shared wording for blocklists.
import { swatch } from "./palette";
import type { BlockedSite, Blocklist } from "./types";

/** Whether two app entries name the same app: Windows program names don't care about case. */
export const samePackage = (a: string, b: string) =>
  a === b || (a.startsWith("win:") && b.startsWith("win:") && a.toLowerCase() === b.toLowerCase());

/** Which devices an app entry acts on: Windows for its programs, installed
 *  web apps, and launchers' games; mobile for Android apps and the games
 *  Android marks. Null for anything else, such as a site or a task service. */
export function platformOf(pkg: string): "Windows" | "Mobile" | null {
  if (/^(win|pwa):/.test(pkg) || pkg === "category:launcher-game") return "Windows";
  if (pkg === "category:game" || /^[a-z]\w*(\.\w+)+$/i.test(pkg)) return "Mobile";
  return null;
}

/** An app entry's second line: the devices it acts on, then its note,
 *  unless the note only names the same devices. */
export function entryNote(pkg: string, note: string | null | undefined): string | null {
  const platform = platformOf(pkg);
  const own = note && note !== platform ? note : null;
  return [platform, own].filter(Boolean).join(" · ") || null;
}

/** "App, youtube.com, and alternative viewers" style summaries. */
export function summary(list: Blocklist): string {
  const mobile = list.apps.some((a) => a.on && a.package === "category:game");
  const launchers = list.apps.some((a) => a.on && a.package === "category:launcher-game");
  if (mobile && launchers) return "Every game on mobile and in launchers";
  if (mobile) return "Every game on mobile";
  if (launchers) return "Every game in launchers";
  // Alternative viewer apps read as "alternative viewers", alongside maintained site lists.
  const apps = list.apps.filter((a) => a.on && a.note !== "Alternative viewer");
  const viewers = list.apps.some((a) => a.on && a.note === "Alternative viewer");
  const sites = list.sites.filter((s) => s.on && !s.allowed && !s.site.startsWith("list:"));
  const parts: string[] = [];
  if (apps.length === 1) parts.push("App");
  else if (apps.length > 1) parts.push(`${apps.length} apps`);
  if (sites.length) parts.push(siteName(sites[0].site) + (sites.length > 1 ? ` +${sites.length - 1}` : ""));
  if (viewers || list.sites.some((s) => s.on && s.site.startsWith("list:"))) parts.push("alternative viewers");
  if (!parts.length) return "Nothing blocked";
  return parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(", ")}${parts.length > 2 ? "," : ""} and ${parts.at(-1)}`;
}

/** "https://www.Example.com/path" → "example.com". */
export const domainOf = (input: string) => input.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^www\./, "").split(/[/?#]/)[0];
export const isDomain = (domain: string) => /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(domain);

/** YouTube videos a search engine plays inside its own results page (Google's,
 *  DuckDuckGo's, and Yahoo's), which Android tells apart by their address. Not a domain. */
export const YOUTUBE_IN_SEARCH = "search:youtube";

/** How a site entry reads: maintained lists and YouTube in search results get
 *  a name. Anything else, such as a domain or an app's name, reads as itself. */
export function siteName(site: string): string {
  // A Map, so an app named "constructor" or "toString" still reads as itself.
  const named = new Map([
    ["list:invidious", "Invidious instances"], ["list:piped", "Piped instances"], [YOUTUBE_IN_SEARCH, "YouTube in search results"],
  ]);
  return named.get(site) ?? site;
}

/** Colours new blocklists take in turn. None is the Curfew indigo, salmon, or gold. */
export const LIST_COLORS = [swatch("Rose"), swatch("Deep rose"), swatch("Orange"), swatch("Purple"), swatch("Light cyan"), swatch("Light olive"), swatch("Violet")];

/** Whether `host` is `site` or one of its subdomains: youtube.com covers m.youtube.com. */
export const onSite = (host: string, site: string) => host === site || host.endsWith(`.${site}`);

/** Whether a blocklist names `host` as a Distraction: the most specific of
 *  its sites covering the host wins, so a switched-on Allowed site
 *  (music.youtube.com) stays apart from a blocked one (youtube.com). A
 *  blocked site switched off still names its past minutes. */
export function listBlocks(list: Blocklist, host: string, live = false): boolean {
  // `live`: only what blocks now, its sites switched on.
  const covering = list.sites.filter((s) => (s.on || (!live && !s.allowed)) && !s.site.startsWith("list:") && onSite(host, s.site));
  const best = covering.reduce<BlockedSite | null>((a, s) => (!a || s.site.length > a.site.length || (s.site.length === a.site.length && !s.allowed) ? s : a), null);
  return !!best && !best.allowed;
}

/** The id of the blocklist naming a Distraction: an app by its name, or a
 *  site by its domain (Distraction time names sites by domain). A list
 *  or site is switched on wins over one where it's switched off, which
 *  still names its past minutes. */
export function blocklistOf(name: string, blocklists: Record<string, Blocklist>): string | undefined {
  const key = name.toLowerCase();
  const lists = Object.entries(blocklists);
  const naming = (on: boolean) => lists.find(([, l]) => l.apps.some((a) => a.label.toLowerCase() === key && (!on || (a.on && l.on))))?.[0];
  if (!isDomain(key) && key !== YOUTUBE_IN_SEARCH) return naming(true) ?? naming(false);
  return naming(true) ?? lists.find(([, l]) => l.on && listBlocks(l, key, true))?.[0] ?? naming(false) ?? lists.find(([, l]) => listBlocks(l, key))?.[0];
}

/** The colour of the blocklist an app or site is on, or grey when it's on
 *  none (Distraction time and the blocked-app screen use it). */
export function blocklistColorOf(label: string, blocklists: Record<string, Blocklist>): string {
  const id = blocklistOf(label, blocklists);
  return id ? blocklists[id].color : "var(--other)";
}

/** One blocklist's share of some Distraction minutes, in its colour. */
export type ListMinutes = { id: string; name: string; color: string; minutes: number };

/** A Day's Distraction minutes (`used`, by app or site) added up by
 *  blocklist, as Distraction time counts them: each goes to the blocklist
 *  the measuring device said (`lists`), or the one naming it, or Other in
 *  grey. By name, Other last. */
export function minutesByList(used: Record<string, number> | undefined, lists: Record<string, string> | undefined, blocklists: Record<string, Blocklist>): ListMinutes[] {
  const out = new Map<string, ListMinutes>();
  for (const [app, m] of Object.entries(used ?? {})) {
    if (!m) continue;
    const said = lists?.[app];
    const id = said && blocklists[said] ? said : blocklistOf(app, blocklists);
    const key = id ?? "~other";
    const part = out.get(key) ?? (id ? { id, name: blocklists[id].name, color: blocklists[id].color, minutes: 0 } : { id: key, name: "Other", color: "var(--other)", minutes: 0 });
    part.minutes += m;
    out.set(key, part);
  }
  return [...out.values()].sort((a, b) => Number(a.id === "~other") - Number(b.id === "~other") || a.name.localeCompare(b.name));
}

/** One thing Reset would change in a premade blocklist. `opens` marks a
 *  change that unblocks something, which makes the whole Reset wait for
 *  the morning; the rest only block more. */
export interface ResetChange { name: string; does: "allows" | "unblocks" | "blocks" | "stops allowing" | "drops"; opens: boolean }

/** What Reset would change, going from `current` to the list as shipped:
 *  entries it adds back, entries the user added that it takes out, and
 *  switched-off entries it turns back on. Notes and labels aren't counted. */
export function resetChanges(current: Blocklist, shipped: Blocklist): ResetChange[] {
  const siteLabel = (s: BlockedSite) => (s.allowed && s.note ? `${s.note} (${s.site})` : siteName(s.site));
  // Two apps can share a label (YouTube and a patched YouTube), so a
  // shared one also names its package.
  const labels = [...current.apps, ...shipped.apps].map((a) => a.package + "\n" + a.label);
  const shared = (label: string) => new Set(labels.filter((l) => l.endsWith("\n" + label))).size > 1;
  const entries = (l: Blocklist) => [
    ...l.apps.map((a) => ({ key: `app:${a.package}`, name: shared(a.label) ? `${a.label} (${a.package})` : a.label, on: a.on, allowed: false })),
    ...l.sites.map((s) => ({ key: `site:${s.site}`, name: siteLabel(s), on: s.on, allowed: !!s.allowed })),
  ];
  const now = new Map(entries(current).map((e) => [e.key, e]));
  const then = new Map(entries(shipped).map((e) => [e.key, e]));
  const changes: ResetChange[] = [];
  for (const e of then.values()) {
    const had = now.get(e.key);
    if (had && had.on === e.on && had.allowed === e.allowed) continue;
    if (!e.on) continue;
    changes.push(e.allowed ? { name: e.name, does: "allows", opens: true } : { name: e.name, does: "blocks", opens: false });
  }
  for (const e of now.values()) {
    if (then.has(e.key)) continue;
    if (!e.on) changes.push({ name: e.name, does: "drops", opens: false });
    else changes.push(e.allowed ? { name: e.name, does: "stops allowing", opens: false } : { name: e.name, does: "unblocks", opens: true });
  }
  return changes;
}
