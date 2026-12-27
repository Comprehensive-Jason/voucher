// What the dashboard and Trends last drew, so opening either again draws at
// once (then refreshes) instead of empty cards that fill in a moment later.
import type { DayTotal, DeviceUsage, Status } from "$core/types";

export type Kept = { status: Status | null; /** Null until a Ledger has answered with it. */ history: DayTotal[] | null; usage: DeviceUsage | null };
const nothing = (): Kept => ({ status: null, history: null, usage: null });
let kept = nothing();

/** The answers kept now. A load takes this once, as it starts, and writes to
 *  what it took: if another Ledger is connected meanwhile, its late answers
 *  go into the copy that was dropped, not among the new Ledger's. */
export const keptNow = () => kept;
/** Starts over, for a newly connected Ledger. */
export function forgetKept() { kept = nothing(); }

/** Tries `load` again soon after one that failed halfway, waiting longer each
 *  time up to the minute the screens poll at anyway, so the hour graphs don't
 *  stand at zero until then. Only between `start` and the stop it returns: a
 *  load still on its way when its screen closes sets off nothing. */
export function retrying(load: () => void, first = 3_000, most = 60_000) {
  let on = false, wait = first, timer: ReturnType<typeof setTimeout> | undefined;
  return {
    failed() {
      clearTimeout(timer);
      if (on && wait < most) timer = setTimeout(load, wait);
      wait = Math.min(most, wait * 2);
    },
    worked() { clearTimeout(timer); wait = first; },
    start() { on = true; return () => { on = false; clearTimeout(timer); wait = first; }; },
  };
}
