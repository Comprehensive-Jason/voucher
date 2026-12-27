// One answer from the Ledger that several cards share, that this device can
// also change, and that another device may have changed since: Markers, and
// what's kept for Insights.
import { sheet } from "./sheet.svelte";

/** Waits while a page slides, so nothing is redrawn under it. */
async function still() {
  while (sheet.moving) await new Promise<void>((go) => sheet.afterSlide(go));
}

/** Reads such an answer and hands it to `take`, one read at a time. An answer
 *  from around a change made here may or may not know of it, so it's dropped
 *  and asked for again once the change is through. */
export class Shared<T> {
  /** Whether anyone has asked at all, and whether this Ledger has been asked. */
  #asked = false;
  #askedThis = false;
  #reading: Promise<void> | null = null;
  /** The read after that one, for everyone who asks afresh meanwhile. */
  #next: Promise<void> | null = null;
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
    if (!this.#reading) {
      if (this.#next) return this.#next; // one has just ended, and the next is about to start
      if (this.#askedThis && !again) return Promise.resolve();
      return this.#start();
    }
    if (!again) return this.#reading;
    const to = this.#ledger;
    return (this.#next ??= this.#reading.then(() => { if (to === this.#ledger) return this.#start(); }));
  }

  /** Asks again, once a card has asked at all. */
  refresh() { return this.#asked ? this.load(true) : null; }

  #start() {
    this.#asked = this.#askedThis = true;
    this.#next = null;
    const to = this.#ledger;
    return (this.#reading = this.#read(to).finally(() => { if (to === this.#ledger) this.#reading = null; }));
  }

  async #read(to: number): Promise<void> {
    for (;;) {
      if (this.#sending) await new Promise<void>((go) => this.#waiting.push(go));
      if (to !== this.#ledger) return;
      const changes = this.#changes;
      let answer: T | undefined, came = false;
      try { answer = await this.#get(); came = true; } catch { /* out of reach, or an older Ledger */ }
      await still();
      if (to !== this.#ledger) return;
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
      await still();
      if (to === this.#ledger) done?.();
      return answer;
    } catch (e) {
      await still();
      throw e;
    } finally {
      this.#changes++;
      if (!--this.#sending) for (const go of this.#waiting.splice(0)) go();
    }
  }

  /** Starts over, for a newly connected Ledger: no answer still on its way counts. */
  forget() { this.#ledger++; this.#askedThis = false; this.#reading = this.#next = null; }
}
