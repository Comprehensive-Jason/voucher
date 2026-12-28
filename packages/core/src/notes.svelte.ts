// What Trends knows besides the numbers: Markers (dated notes, some written
// by the Ledger when a rule changed), the Curfew question's answers, why
// Unlocks happened. Markers are shared by every card that draws them: loaded
// by the first, and refreshed with the numbers, since another device may have
// added one.
import { ledger, sameAnswer } from "./api";
import { curfew } from "./curfew.svelte";
import { Shared } from "./shared";
import { clock as clockIn, dayOf } from "./time";
import type { Marker, Verdict } from "./types";

class Notes {
  markers = $state.raw<Marker[]>([]);
  #kept = new Shared(
    () => ledger<Marker[]>("GET", "/markers"),
    // The same Markers again keep what's drawn.
    (markers) => { if (!sameAnswer(markers, this.markers)) this.markers = markers; },
  );

  /** Loads Markers once; later calls wait on the same load. `again` asks afresh. */
  load(again = false) { return this.#kept.load(again); }

  /** Asks again, once a card has asked at all. */
  refresh() { return this.#kept.refresh(); }

  /** Adds a Marker, and gives back when the Ledger filed it, which names it. */
  async add(text: string, at?: string): Promise<string> {
    let made!: Marker;
    await this.#kept.change(async () => { made = await ledger<Marker>("POST", "/marker", at ? { text, at } : { text }); });
    await this.#kept.load(true);
    return made.at;
  }

  async remove(at: string) {
    await this.#kept.change(
      () => ledger("POST", `/marker/remove?at=${encodeURIComponent(at)}`),
      () => { this.markers = this.markers.filter((m) => m.rule || m.at !== at); },
    );
  }

  /** Starts over, for a newly connected Ledger. */
  forget() { this.#kept.forget(); this.markers = []; }

  #byDay = $derived.by(() => {
    const out = new Map<string, Marker[]>();
    for (const m of this.markers) { const d = dayOfMoment(m.at); out.set(d, [...(out.get(d) ?? []), m]); }
    return out;
  });
  /** Markers in a Day, oldest first. */
  on(day: string): Marker[] { return this.#byDay.get(day) ?? []; }
  /** A Day's Markers as tooltip lines, after the Day's own line. */
  lines(day: string) { return this.on(day).map((m) => `\n${m.text}`).join(""); }
}

export const notes = new Notes();

/** The key for the Markers a chart shows, the same on every card: one
 *  "Marker" entry when any is in view. Markers written by hand and the ones a
 *  rule change adds look the same; their words tell them apart ("Unlock
 *  length 10 to 15 min"). `kind` is how the chart draws them: "flag" for a
 *  flag on its pole, "markerline" for a hairline across the chart
 *  (MarkerLines), "corner" for a tick on a grid square. */
export function markerKeys(shown: unknown[], kind: "flag" | "markerline" | "corner" = "flag") {
  return shown.length ? [{ kind, color: "var(--marker)", label: "Marker" }] : [];
}

/** The Day a moment belongs to: a Day runs from Curfew's end to the next, so
 *  01:00 counts toward the evening before. On the Ledger's clock once its
 *  time zone is known, else this device's. */
export function dayOfMoment(at: string): string {
  if (curfew.zone) return dayOf(at, curfew.zone, curfew.endAt);
  const d = new Date(at);
  if (d.getHours() + d.getMinutes() / 60 < curfew.end) d.setDate(d.getDate() - 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** A moment's clock time as a fraction of hours (13.5 is 13:30). */
export function hourOfMoment(at: string): number {
  if (curfew.zone) {
    const hhmm = clockIn(at, curfew.zone);
    return Number(hhmm.slice(0, 2)) + Number(hhmm.slice(3, 5)) / 60;
  }
  const d = new Date(at);
  return d.getHours() + d.getMinutes() / 60;
}

/** "13:30", on the same clock as dayOfMoment. */
export const clock = (at: string) => {
  if (curfew.zone) return clockIn(at, curfew.zone);
  const d = new Date(at);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/** Answers the Curfew question for a Day (null clears it). */
export const answerVerdict = (day: string, verdict: Verdict | null) => ledger("POST", "/verdict", { day, verdict });

/** Marks a Day sick, or undoes it. The Ledger takes only today and yesterday, and an undo only once the Day it was marked in is over. */
export const markSick = (day: string, sick: boolean) => ledger("POST", "/sick", { day, sick });

/** The Day it is now. */
export const dayNow = () => dayOfMoment(new Date().toISOString());

/** The Marker a sick Day starts from. */
export const SICK = "Sick";
/** Whether a Marker is a hand-written "Sick". */
export const saysSick = (m: Pick<Marker, "text" | "rule">) => !m.rule && m.text.trim().toLowerCase() === SICK.toLowerCase();

/** Today's "Sick" Markers written by hand, and a Day's Markers less those,
 *  for a sick Day, whose own mark already says it. */
export const sickMarkers = (day: string) => notes.on(day).filter(saysSick);
export const markersBeside = (day: string, sick: boolean | undefined) => (sick ? notes.on(day).filter((m) => !saysSick(m)) : notes.on(day));

/** Life events offered as one-tap Markers (after the Curfew question, for now); "Other…" takes any text. */
export const MARKER_CHOICES = ["New medication or dose", SICK, "Travel", "Exam or deadline", "New term"];

/** The reasons offered after an Unlock; the phone's notification offers the same ones (WhyNow.kt). */
export const REASONS = ["Bored", "Avoiding a task", "Tired", "Waiting", "Anxious", "Urgent", "Habit"];

/** What's asked after an Unlock. `kept` is the reason a tear that carries on an
 *  Unlock keeps unless another is tapped (Glance.question asks the same). */
export const whyQuestion = (kept: string | null) =>
  !kept ? "Why now?" : kept === "habit" ? "Still out of habit?" : `Still ${kept}?`;

/** Records why the Unlock just now happened. */
export const giveReason = (reason: string) => ledger("POST", "/reason", { reason: reason.toLowerCase() });

/** Whether a Day's Distraction minutes were measured: false means its zero is "unknown", not "none". */
export const measured = (d: { reported?: boolean; used?: Record<string, number> }) =>
  d.reported ?? Object.keys(d.used ?? {}).length > 0;
