// What the Ledger keeps for Insights (dismissals and Experiments), shared by
// the card and its sheets, and the requests that change it. It's refreshed
// with the numbers, since another device may have changed it. A Ledger from before Insights doesn't know GET /insights; then nothing
// is dismissed and nothing is being tried.
import { ledger, sameAnswer } from "../api";
import type { Experiment, Finding, InsightsState, Suggestion } from "./types";

class Insights {
  state = $state<InsightsState>({ dismissed: {}, experiments: [] });
  /** Whether this Ledger keeps Insights at all (false for an older one). */
  kept = $state(true);
  #loading: Promise<void> | null = null;
  /** Goes up with every request and every change made here, so an answer from before either is dropped. */
  #turn = 0;
  /** Dismissals on their way. The card shows each at once, so no answer may show the list without it meanwhile. */
  #changing = 0;

  /** Loads it once; `again` asks the Ledger afresh. */
  load(again = false) {
    if (!this.#loading || again) {
      this.#loading = (async () => {
        const turn = ++this.#turn;
        try {
          const state = await ledger<InsightsState>("GET", "/insights");
          this.#known = true;
          this.kept = true;
          // The same again keeps what's drawn.
          if (turn === this.#turn && !this.#changing && !sameAnswer(state, this.state)) this.state = state;
        } catch { this.kept = this.#known; } // one that has answered before is only out of reach
      })();
    }
    return this.#loading;
  }

  /** Whether this Ledger has ever answered. */
  #known = false;

  /** Asks again, once the card has asked at all. */
  refresh() { return this.#loading ? this.load(true) : null; }

  async dismiss(f: Finding) {
    await this.#change("/insights/dismiss", { id: f.id, kind: f.kind, value: f.value });
  }

  async undismiss(id: string) {
    await this.#change("/insights/undismiss", { id });
  }

  async #change(path: string, body: unknown) {
    this.#changing++;
    try {
      const dismissed = await ledger<InsightsState["dismissed"]>("POST", path, body);
      this.#turn++;
      this.state = { ...this.state, dismissed };
    } finally { this.#changing--; }
  }

  /** Starts an Experiment from a suggestion: the rule change and its Marker, in one request. */
  async start(s: Suggestion, finding: string): Promise<Experiment> {
    const e = await ledger<Experiment>("POST", "/experiment", { change: s.change, text: s.text, measure: s.measure, finding });
    await this.load(true);
    return e;
  }

  /** Sends a due Experiment's verdict, worked out here, to the Ledger. */
  async judge(id: number, v: { title: string; text: string; outcome: string; back: string }) {
    await ledger("POST", "/experiment/verdict", { id, ...v });
    await this.load(true);
  }

  /** Keep it, Go back, or end early. */
  async end(id: number, keep: boolean) {
    await ledger("POST", "/experiment/end", { id, keep });
    await this.load(true);
  }
}

export const insights = new Insights();
