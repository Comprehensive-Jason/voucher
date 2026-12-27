// What the Ledger keeps for Insights (dismissals and Experiments), shared by
// the card and its sheets, and the requests that change it. It's refreshed
// with the numbers, since another device may have changed it. A Ledger from
// before Insights doesn't know GET /insights; then nothing is dismissed and
// nothing is being tried.
import { ledger, sameAnswer } from "../api";
import { Shared } from "../shared";
import type { Experiment, Finding, InsightsState, Suggestion } from "./types";

const nothing = (): InsightsState => ({ dismissed: {}, experiments: [] });

class Insights {
  /** What the Ledger last said. */
  #said = $state.raw(nothing());
  /** Dismissals on their way, which show at once. */
  #dismissing = $state.raw<InsightsState["dismissed"]>({});
  state = $derived<InsightsState>({ ...this.#said, dismissed: { ...this.#said.dismissed, ...this.#dismissing } });
  /** Whether this Ledger keeps Insights at all (false for an older one). */
  kept = $state(true);
  /** Whether this Ledger has ever answered: one that has is only out of reach when it doesn't. */
  #known = false;
  #kept = new Shared(
    () => ledger<InsightsState>("GET", "/insights"),
    (said) => {
      this.#known = this.kept = true;
      // The same again keeps what's drawn.
      if (!sameAnswer(said, this.#said)) this.#said = said;
    },
    () => { this.kept = this.#known; },
  );

  /** Loads it once; `again` asks the Ledger afresh. */
  load(again = false) { return this.#kept.load(again); }

  /** Asks again, once the card has asked at all. */
  refresh() { return this.#kept.refresh(); }

  /** Hides a finding at once; it's back if the Ledger doesn't take that. */
  async dismiss(f: Finding) {
    const as = { at: new Date().toISOString(), kind: f.kind, value: f.value };
    this.#dismissing = { ...this.#dismissing, [f.id]: as };
    try {
      await this.#kept.change(
        () => ledger("POST", "/insights/dismiss", { id: f.id, kind: f.kind, value: f.value }),
        () => { this.#said = { ...this.#said, dismissed: { ...this.#said.dismissed, [f.id]: as } }; },
      );
    } finally {
      // Unless it's another one by now: the same finding, on a newly connected Ledger.
      if (this.#dismissing[f.id] === as) {
        const { [f.id]: _, ...rest } = this.#dismissing;
        this.#dismissing = rest;
      }
    }
  }

  /** Starts an Experiment from a suggestion: the rule change and its Marker, in one request. */
  async start(s: Suggestion, finding: string): Promise<Experiment> {
    const e = await this.#kept.change(() => ledger<Experiment>("POST", "/experiment", { change: s.change, text: s.text, measure: s.measure, finding }));
    await this.load(true);
    return e;
  }

  /** Sends a due Experiment's verdict, worked out here, to the Ledger. */
  async judge(id: number, v: { title: string; text: string; outcome: string; back: string }) {
    await this.#kept.change(() => ledger("POST", "/experiment/verdict", { id, ...v }));
    await this.load(true);
  }

  /** Keep it, Go back, or end early. */
  async end(id: number, keep: boolean) {
    await this.#kept.change(() => ledger("POST", "/experiment/end", { id, keep }));
    await this.load(true);
  }

  /** Starts over, for a newly connected Ledger. */
  forget() { this.#kept.forget(); this.#known = false; this.kept = true; this.#said = nothing(); this.#dismissing = {}; }
}

export const insights = new Insights();
