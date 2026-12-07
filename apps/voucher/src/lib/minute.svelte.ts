// A clock for Rules' "in 6 h 4 min" countdowns: it moves every few seconds,
// so a countdown on a page left open keeps counting down.
class Minute {
  now = $state(Date.now());
  constructor() {
    if (typeof window !== "undefined") setInterval(() => (this.now = Date.now()), 15_000);
  }
}

export const minute = new Minute();
