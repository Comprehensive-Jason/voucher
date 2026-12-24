// How each Activity source is named and coloured everywhere in the app. Every
// source is a group the Ledger names (Tasks, Reading, …); a log entry names
// its source by prefix (`reading:…`), or by its service (`todoist:…`) for
// tasks. A colour chosen on Rules replaces the default.
import { custom } from "./colors.svelte";
import { swatch } from "./palette";
import type { SourceKind } from "./types";
export interface SourceStyle {
  name: string; short: string; color: string; sub?: string;
  /** For a task service: where its API token is found, shown beside its token field. */
  tokenHelp?: string;
}

/** Defaults for the sources Voucher ships with, and for ones from before
 *  groups (`readwise`, `moonreader`) that older log entries still name. None
 *  may sit near salmon (Unlocks) or gold (the Daily goal); see palette.ts. */
export const SOURCES: Record<string, SourceStyle> = {
  tasks: { name: "Tasks", short: "Tasks", color: swatch("Blue") },
  obsidian: { name: "Obsidian", short: "Obsidian", color: swatch("Violet") },
  workout: { name: "Workout", short: "Workout", color: swatch("Orange") },
  reading: { name: "Reading", short: "Reading", color: swatch("Light olive") },
  readwise: { name: "Readwise Reader", short: "Reader", color: swatch("Light olive") },
  moonreader: { name: "Moon+ Reader", short: "Moon+", color: swatch("Olive") },
  anki: { name: "Anki", short: "Anki", color: swatch("Light purple") },
  steps: { name: "Steps", short: "Steps", color: swatch("Teal") },
  plans: { name: "Showing up", short: "Showing up", color: swatch("Cyan") },
};

/** The task services, members of the Tasks group. */
const SERVICES: Record<string, SourceStyle> = {
  todoist: { name: "Todoist", short: "Todoist", color: swatch("Blue"), sub: "your completed tasks", tokenHelp: "An API token: in Todoist, Settings, Integrations, Developer." },
  clickup: { name: "ClickUp", short: "ClickUp", color: swatch("Light blue"), sub: "assigned to you", tokenHelp: "A personal API token: in ClickUp, Settings, Apps." },
};

/** Colours for groups the user makes, in the order new ones take them (light
 *  swatches from the palette, so the picker shows them as chosen). A group
 *  without a saved colour takes one by its id's hash, so entries keep their
 *  places: the two near gold were swapped in place for light blue and pale orange. */
export const SPARE = [swatch("Light cyan"), swatch("Light olive"), swatch("Light purple"), swatch("Light orchid"), swatch("Light blue"), swatch("Light teal"), swatch("Pale orange")];

/** Earnings name a service; they count toward the Tasks group. */
export const groupOf = (id: string) => (SERVICES[id] ? "tasks" : id);

/** The order sources are listed in everywhere (Rules, the hour chart's list,
 *  and its bars from the bottom up): Tasks, Workout, and Steps first, since
 *  they're the ones that aren't time in an app, then the rest by name. */
const PINNED = ["tasks", "workout", "steps", "plans"];
export function compareSources(a: { id: string; name: string }, b: { id: string; name: string }): number {
  const rank = (id: string) => (PINNED.includes(id) ? PINNED.indexOf(id) : PINNED.length);
  return rank(a.id) - rank(b.id) || a.name.localeCompare(b.name);
}

export function styleOf(id: string): SourceStyle {
  const key = groupOf(id);
  const known = SOURCES[key];
  const name = custom.names[key];
  const n = [...key].reduce((a, c) => a + c.charCodeAt(0), 0);
  const base = known ?? { name: key.replace(/^app\./, ""), short: key.replace(/^app\./, ""), color: SPARE[n % SPARE.length] };
  // A name set in Rules wins over the shipped one, short form included.
  const named = name && name !== base.name ? { ...base, name, short: name } : base;
  const color = custom.sources[key];
  return color ? { ...named, color } : named;
}

/** A task service (Todoist, ClickUp) by its own name, or any other source. */
export function serviceOf(id: string): SourceStyle {
  return SERVICES[id] ?? styleOf(id);
}

/** The colour a source is drawn in before any choice on Rules. */
export function defaultColorOf(id: string): string {
  const key = groupOf(id);
  return SOURCES[key]?.color ?? SPARE[[...key].reduce((a, c) => a + c.charCodeAt(0), 0) % SPARE.length];
}

export function sourceOf(task: string): SourceStyle {
  return styleOf(task.split(":")[0]);
}

/** Poll problems that a new token fixes, as opposed to a service having a bad moment. */
export function needsToken(problem: string | undefined): boolean {
  return problem === "sign-in expired" || problem === "not connected";
}

/** The Workout heart rate a Ledger uses until one is set (DEFAULT_WORKOUT_HEART_RATE in the Ledger). */
export const DEFAULT_WORKOUT_HEART_RATE = 150;

/** How far each kind of source's rate can go: minutes or steps per Voucher. */
export const RATE_RANGE: Record<SourceKind, { min: number; max: number; step: number }> = {
  // Up to 150: a Ledger that paid one Voucher per 5 tasks converts to 5 x 30.
  tasks: { min: 10, max: 150, step: 5 },
  workout: { min: 5, max: 30, step: 5 },
  focus: { min: 10, max: 120, step: 5 },
  steps: { min: 500, max: 10000, step: 500 },
  plans: { min: 10, max: 120, step: 5 },
};

/** Short unit for a source’s progress toward a Voucher. */
export function unitOf(kind: SourceKind): string {
  if (kind === "tasks") return "task min";
  if (kind === "workout") return "zone min";
  if (kind === "steps") return "steps";
  return "min";
}

/** "1 per 30 min", "1 per 30 task min", "1 per 2,000 steps". */
export function rateText(kind: SourceKind, every: number): string {
  return `1 per ${every.toLocaleString("en-US")} ${unitOf(kind)}`;
}

/** A source member that is a site rather than an app: `site:readwise.io`
 *  counts time on readwise.io and its subdomains in a browser. */
export const isSite = (member: string) => member.startsWith("site:");

/** How a source member reads: its label, or else its name without the
 *  `win:`, `pwa:`, or `site:` in front ("Obsidian.exe", "readwise.io"). */
export const memberName = (member: string, labels?: Record<string, string>) =>
  labels?.[member] ?? member.replace(/^(win|pwa|site):/, "");
