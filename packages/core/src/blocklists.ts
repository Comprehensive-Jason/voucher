// Shared wording for blocklists.
import { swatch } from "./palette";
import type { BlockedSite, Blocklist } from "./types";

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
  if (sites.length) parts.push(sites[0].site + (sites.length > 1 ? ` +${sites.length - 1}` : ""));
  if (viewers || list.sites.some((s) => s.on && s.site.startsWith("list:"))) parts.push("alternative viewers");
  if (!parts.length) return "Nothing blocked";
  return parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(", ")}${parts.length > 2 ? "," : ""} and ${parts.at(-1)}`;
}

/** "https://www.Example.com/path" → "example.com". */
export const domainOf = (input: string) => input.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^www\./, "").split(/[/?#]/)[0];
export const isDomain = (domain: string) => /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(domain);

/** How a site entry reads: maintained lists get a name. */
export function siteName(site: string): string {
  const lists: Record<string, string> = { "list:invidious": "Invidious instances", "list:piped": "Piped instances" };
  return lists[site] ?? site;
}

/** Colours new blocklists take in turn. None is the Curfew indigo, salmon, or gold. */
export const LIST_COLORS = [swatch("Rose"), swatch("Deep rose"), swatch("Orange"), swatch("Purple"), swatch("Light cyan"), swatch("Light olive"), swatch("Violet")];

/** Whether `host` is `site` or one of its subdomains: youtube.com covers m.youtube.com. */
export const onSite = (host: string, site: string) => host === site || host.endsWith(`.${site}`);

/** Whether a blocklist names `host` as a Distraction: the most specific of
 *  its sites covering the host wins, so a switched-on Allowed site
 *  (music.youtube.com) stays apart from a blocked one (youtube.com). A
 *  blocked site switched off still names its past minutes. */
export function listBlocks(list: Blocklist, host: string): boolean {
  const covering = list.sites.filter((s) => (s.on || !s.allowed) && !s.site.startsWith("list:") && onSite(host, s.site));
  const best = covering.reduce<BlockedSite | null>((a, s) => (!a || s.site.length > a.site.length || (s.site.length === a.site.length && !s.allowed) ? s : a), null);
  return !!best && !best.allowed;
}

/** The id of the blocklist naming a Distraction: an app by its name, or a
 *  site by its domain (Distraction time names sites by domain). */
export function blocklistOf(name: string, blocklists: Record<string, Blocklist>): string | undefined {
  const key = name.toLowerCase();
  return Object.entries(blocklists).find(([, l]) => l.apps.some((a) => a.label.toLowerCase() === key))?.[0]
    ?? (isDomain(key) ? Object.entries(blocklists).find(([, l]) => listBlocks(l, key))?.[0] : undefined);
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
