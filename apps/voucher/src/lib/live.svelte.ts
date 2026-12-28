// The Today screen's live state, shared by the phone screen and the tablet's
// first column: the Ledger's latest answer, a one-second clock for the Unlock
// countdown, and a request the Ledger answers the moment anything changes.
import { applyNow, nextToday, today, tear } from "$lib/device";
import { LEDGER_CHANGED } from "$core/api";
import { modeOf, type Today } from "$core/types";
import { actionFailed } from "$core/toast.svelte";

/** How often to ask the Ledger again, where it can't say when it changes. A
 *  dev build asks every few seconds, so changes made while testing show up
 *  almost at once. */
export const POLL_MS = import.meta.env.DEV ? 3_000 : 30_000;
/** After an answer, the least time before the next, so a Ledger changing
 *  again and again isn't asked without end. */
const GAP_MS = 500;
/** How long to leave a Ledger that can't be waited on before asking it plainly. */
const RETRY_MS = 3_000;

/** Resolves in `ms`, or sooner if the app comes back to the front or `over` says to stop. */
function pause(ms: number, over: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const visible = () => { if (!document.hidden) done(); };
    const done = () => { clearTimeout(timer); document.removeEventListener("visibilitychange", visible); over.removeEventListener("abort", done); resolve(); };
    const timer = setTimeout(done, ms);
    document.addEventListener("visibilitychange", visible);
    over.addEventListener("abort", done);
    if (over.aborted) done();
  });
}

/** The last answer any screen showed, so a screen opened again (back from
 *  Rules, say) starts from it instead of blank while it asks again. */
let lastData: Today | null = null;

export class Live {
  data = $state.raw<Today | null>(null);
  error = $state<string | null>(null);
  now = $state(Math.floor(Date.now() / 1000));
  mode = $derived(this.data ? modeOf(this.data, this.now) : "locked");
  /** Starts from the last answer, or from `data`. */
  constructor(data: Today | null = lastData) { this.data = data; }

  /** The Unlock end we've already refreshed for, so it happens once. */
  #refreshedFor: number | null = null;

  // Requests can overlap (a slow answer, then the next poll), and answers can
  // come back out of order. An older answer arriving late would set the
  // screen back: a source that just earned would earn again a moment later,
  // replaying its fill and drop. So each answer is numbered by when it was
  // asked, and one asked before the answer on screen is dropped.
  #asked = 0;
  #shown = 0;

  refresh = async () => {
    const n = ++this.#asked;
    try {
      this.#show(n, await today());
    } catch (e) { if (n >= this.#shown) this.error = String(e); }
  };

  /** Shows the answer asked for `n`th, and has the other panels look again if it's news. */
  #show(n: number, data: Today) {
    if (n < this.#shown) return;
    const before = this.data?.revision;
    this.#shown = n; this.data = lastData = data; this.error = null;
    if (before && data.revision && data.revision !== before) window.dispatchEvent(new Event(LEDGER_CHANGED));
  }

  /** Keeps up with the Ledger: asks it to answer when anything changes, over
   *  and over. Behind another app, or with a Ledger that can't (an older one,
   *  or out of reach), it asks every POLL_MS instead. */
  async #follow(over: AbortSignal) {
    while (!over.aborted) {
      const asked = Date.now();
      const revision = !document.hidden && !this.error && this.data?.revision;
      const n = revision ? ++this.#asked : 0;
      const data = revision ? await nextToday(revision) : null;
      if (over.aborted) return;
      if (data) {
        this.#show(n, data);
        if (Date.now() - asked < GAP_MS) await pause(GAP_MS, over);
        continue;
      }
      await pause(revision ? RETRY_MS : POLL_MS, over);
      if (!over.aborted) await this.refresh();
    }
  }

  /** Tears `count` Vouchers off; true if the Ledger took it. One it turns
   *  down says so by the stack, as a short message ($core/toast.svelte.ts);
   *  connection trouble is the Ledger notice's, and stays in `error`. One
   *  at a time: a second starts from the Bank the first left, so two that
   *  both go unanswered drop it by both. */
  tear = (count: number): Promise<boolean> => {
    const run = this.#tearing.then(() => this.#tearOne(count));
    this.#tearing = run;
    return run;
  };
  #tearing: Promise<unknown> = Promise.resolve();
  #tearOne = async (count: number): Promise<boolean> => {
    const before = this.data?.bank, left = this.data?.sickLeft;
    try {
      const data = await tear(count);
      // Torn: the phone stops blocking now, not at its next pass.
      applyNow();
      // A tear's answer is the newest there is: polls still on their way were
      // asked before it landed, so they're dropped. Torn but with no answer
      // after it, the tear still counts: the Bank shown drops by it (so the
      // stack can't offer the same Voucher again once its own count lets go)
      // until an answer asked after it comes back. A poll may already show
      // it spent, so it drops from the Bank before the tear, not twice.
      this.#shown = ++this.#asked;
      this.unconfirmed = !data;
      if (data) { this.data = lastData = data; this.error = null; }
      else {
        if (this.data) {
          // A sick Day tears no more than it has left, whatever was asked for.
          const torn = Math.min(count, left ?? count);
          this.data = lastData = {
            ...this.data, bank: Math.max(0, Math.min(this.data.bank, (before ?? this.data.bank) - torn)),
            sickLeft: left == null || this.data.sickLeft === null ? this.data.sickLeft : Math.min(this.data.sickLeft, left - torn),
          };
        }
        this.refresh();
      }
      this.tornAt = Date.now();
      return true;
    } catch (e) {
      if (!actionFailed(e, "Couldn't tear: the Ledger said no.")) this.error = String(e);
      return false;
    }
  };
  /** Whether the last tear landed with no answer after it. */
  unconfirmed = $state(false);
  /** When this screen last unlocked, for the "Why now?" chips (0: not yet). */
  tornAt = $state(0);

  /** Starts the clock and following the Ledger; returns the function that stops them. */
  start(): () => void {
    const over = new AbortController();
    this.refresh().then(() => this.#follow(over.signal));
    const tick = setInterval(() => {
      this.now = Math.floor(Date.now() / 1000);
      const end = this.data?.unlockEndsAt;
      // Ask the Ledger again as soon as an Unlock runs out, even if a tick was late.
      if (end && this.now >= end && this.#refreshedFor !== end) {
        this.#refreshedFor = end;
        this.refresh();
      }
    }, 1000);
    return () => { clearInterval(tick); over.abort(); };
  }
}
