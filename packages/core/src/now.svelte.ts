// The time now, for the current-time line on the cards that chart today
// against the clock (Vouchers earned, Distraction time, Pace to goal, and
// Planned vs actual). It moves every 30 seconds, and at once when the app
// comes back into view, so a line on a page left open keeps up.
class Now {
  ms = $state(Date.now());
  constructor() {
    if (typeof window === "undefined") return;
    setInterval(() => (this.ms = Date.now()), 30_000);
    document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") this.ms = Date.now(); });
  }
  /** Now as an ISO moment, for the time helpers that take one. */
  get iso() { return new Date(this.ms).toISOString(); }
}

export const now = new Now();
