// What Trends knows besides the numbers: Markers (dated notes, some written
// by the Ledger when a rule changed), the Curfew question's answers, why
// Unlocks happened. Markers are shared by every card that draws them: loaded
// by the first, and refreshed with the numbers, since another device may have
// added one.
import { ledger, sameAnswer } from "./api";
import { curfew } from "./curfew.svelte";
import { clock as clockIn, dayOf } from "./time";
import type { Marker, Verdict } from "./types";

class Notes {
  markers = $state.raw<Marker[]>([]);
  #loading: Promise<void> | null = null;
  /** Goes up with every request and every change made here, so an answer from before either is dropped. */
  #turn = 0;

  /** Loads Markers once; later calls wait on the same load. */
  load(again = false) {
    if (!this.#loading || again) {
      this.#loading = (async () => {
        const turn = ++this.#turn;
        try {
          const markers = await ledger<Marker[]>("GET", "/markers");
          // The same Markers again keep what's drawn.
          if (turn === this.#turn && !sameAnswer(markers, this.markers)) this.markers = markers;
        } catch { /* an older Ledger has none */ }
      })();
    }
    return this.#loading;
  }

  /** Asks again, once a card has asked at all. */
  refresh() { return this.#loading ? this.load(true) : null; }

  async add(text: string, at?: string) {
    await ledger("POST", "/marker", at ? { text, at } : { text });
    await this.load(true);
  }

  async remove(at: string) {
    const markers = await ledger<Marker[]>("POST", `/marker/remove?at=${encodeURIComponent(at)}`);
    this.#turn++;
    this.markers = markers;
  }

  /** Markers in a Day, oldest first. */
  on(day: string) {
    return this.markers.filter((m) => dayOfMoment(m.at) === day);
  }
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

/** The Day it is now. */
export const dayNow = () => dayOfMoment(new Date().toISOString());

/** Life events offered as one-tap Markers (after the Curfew question, for now); "Other…" takes any text. */
export const MARKER_CHOICES = ["New medication or dose", "Sick", "Travel", "Exam or deadline", "New term"];

/** The reasons offered after an Unlock; the phone's notification offers the same ones (WhyNow.kt). */
export const REASONS = ["Bored", "Avoiding a task", "Tired", "Waiting", "Anxious", "Urgent", "Habit"];

/** Records why the Unlock just now happened. */
export const giveReason = (reason: string) => ledger("POST", "/reason", { reason: reason.toLowerCase() });

/** Whether a Day's Distraction minutes were measured: false means its zero is "unknown", not "none". */
export const measured = (d: { reported?: boolean; used?: Record<string, number> }) =>
  d.reported ?? Object.keys(d.used ?? {}).length > 0;
