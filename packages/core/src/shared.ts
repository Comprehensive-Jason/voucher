// One answer from the Ledger that several cards share, that this device can
// also change, and that another device may have changed since: Markers, and
// what's kept for Insights.
import { sheet } from "./sheet.svelte";

/** Reads such an answer and hands it to `take`. An answer from around a
 *  change made here may or may not know of it, so it's dropped and asked for
 *  again once the change is through. */
export class Shared<T> {
  #reading: Promise<void> | null = null;
  #asked = false;
  /** Goes up with every read, so only the newest one counts. */
  #turn = 0;
  /** Goes up as a change starts and as it ends. */
  #changes = 0;
  #sending = 0;
  /** Reads waiting for the changes on their way. */
  #waiting: (() => void)[] = [];
  /** Goes up when another Ledger is connected. */
  #ledger = 0;
  #get: () => Promise<T>;
  #take: (answer: T) => void;
  #failed: () => void;

  constructor(get: () => Promise<T>, take: (answer: T) => void, failed: () => void = () => {}) {
    this.#get = get; this.#take = take; this.#failed = failed;
  }

  /** Reads it once, and later calls wait on the same read; `again` asks afresh. */
  load(again = false): Promise<void> {
    this.#asked = true;
    if (!this.#reading || again) this.#reading = this.#read(++this.#turn);
    return this.#reading;
  }

  /** Asks again, once a card has asked at all. */
  refresh() { return this.#asked ? this.load(true) : null; }

  async #read(turn: number): Promise<void> {
    for (;;) {
      if (this.#sending) await new Promise<void>((go) => this.#waiting.push(go));
      if (turn !== this.#turn) return this.#reading ?? undefined; // a newer read has it
      const changes = this.#changes;
      let answer: T | undefined, came = false;
      try { answer = await this.#get(); came = true; } catch { /* out of reach, or an older Ledger */ }
      // Nothing is redrawn under a page that's sliding.
      if (sheet.moving) await new Promise<void>((go) => sheet.afterSlide(go));
      if (turn !== this.#turn) return this.#reading ?? undefined;
      if (!came) return this.#failed();
      if (changes === this.#changes) return this.#take(answer as T);
    }
  }

  /** Sends a change. `done` shows it here, unless another Ledger was connected meanwhile. */
  async change<A>(send: () => Promise<A>, done?: () => void): Promise<A> {
    const to = this.#ledger;
    this.#changes++; this.#sending++;
    try {
      const answer = await send();
      if (to === this.#ledger) done?.();
      return answer;
    } finally {
      this.#changes++;
      if (!--this.#sending) for (const go of this.#waiting.splice(0)) go();
    }
  }

  /** Starts over, for a newly connected Ledger: no answer still on its way counts. */
  forget() { this.#ledger++; this.#turn++; this.#reading = null; }
}
