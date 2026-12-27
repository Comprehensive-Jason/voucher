// Past Days as the hour graphs draw them (GET /day), shared by the two, so
// each Day is asked for and kept once. The Days a graph has in view always
// stay; of the others, the longest unused go first. When the last graph
// closes they all go, so the next one to open asks for them afresh, from
// whichever Ledger is connected by then.
import { SvelteMap } from "svelte/reactivity";
import { ledger } from "$core/api";
import type { DaySummary } from "$core/types";

/** Days kept, counting those in view. */
export const KEPT = 40;
/** How long a Day in view that didn't come waits before it's asked for again: longer each time, up to the second. */
const RETRY_MS = [3_000, 60_000];

class PastDays {
  /** A map, so a Day arriving redraws only what waits for it. */
  #days = new SvelteMap<string, DaySummary>();
  /** Whether any Day since the first graph opened had a night, though it may have gone since. */
  slept = $state(false);
  // Outside Svelte state, so asking for a Day redraws nothing.
  /** The Days kept, the longest unused first. */
  #used = new Set<string>();
  /** Days on their way, so scrolling past one asks for it once. Replaced once
   *  no graph is open, so an answer still on its way then is dropped. */
  #asking = new Set<string>();
  /** Days asked for and answered since a graph last opened: one that opens has each Day asked for again. */
  #fresh = new Set<string>();
  /** How many graphs have opened. */
  #opened = 0;
  /** How long each Day that failed waits next. */
  #waits = new Map<string, number>();
  /** The Days each open graph has in view. */
  #views = new Set<() => string[]>();

  /** A Day's answer, once it has come. */
  get(day: string): DaySummary | undefined { return this.#days.get(day); }

  /** Opens a graph, which keeps the Days `view` returns until the returned function is called. */
  open(view: () => string[]): () => void {
    this.#views.add(view);
    this.#fresh.clear();
    this.#opened++;
    return () => {
      this.#views.delete(view);
      if (this.#views.size) return;
      this.#days.clear();
      this.#used.clear();
      this.#waits.clear();
      this.slept = false;
      this.#asking = new Set();
    };
  }

  /** Fetches a Day a graph shows or nears. One that fails is asked for again while it's in view. */
  async load(day: string) {
    if (this.#used.delete(day)) this.#used.add(day);
    const asking = this.#asking, opened = this.#opened;
    if (this.#fresh.has(day) || asking.has(day)) return;
    asking.add(day);
    const got = await ledger<DaySummary>("GET", `/day?date=${day}`).catch(() => null);
    if (asking !== this.#asking) return;
    asking.delete(day);
    if (!got) {
      const wait = this.#waits.get(day) ?? RETRY_MS[0];
      this.#waits.set(day, Math.min(RETRY_MS[1], wait * 2));
      setTimeout(() => { if (asking === this.#asking && this.#inView().has(day)) this.load(day); }, wait);
      return;
    }
    this.#waits.delete(day);
    this.#days.set(day, got);
    if (got.sleep) this.slept = true;
    this.#used.add(day);
    if (opened === this.#opened) this.#fresh.add(day);
    this.#trim();
    // A graph that opened meanwhile may need a newer answer than this one.
    if (opened !== this.#opened && this.#inView().has(day)) await this.load(day);
  }

  /** The Days any open graph has in view. */
  #inView() { return new Set([...this.#views].flatMap((view) => view())); }

  #trim() {
    if (this.#used.size <= KEPT) return;
    const inView = this.#inView();
    for (const day of this.#used) {
      if (this.#used.size <= KEPT) return;
      if (inView.has(day)) continue;
      this.#used.delete(day);
      this.#fresh.delete(day);
      this.#days.delete(day);
    }
  }
}
export const pastDays = new PastDays();
