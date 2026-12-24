import { RULES_CHANGED } from "$core/api";

/** How long to wait before asking a Ledger that didn't answer again. */
const AGAIN = 3000;

/** Runs `load` now, then again every few seconds, and as soon as the Ledger
 *  notice's Retry gets through, until `done`: an editor drawn from a saved
 *  copy takes no taps before that, so it mustn't wait forever after one failed
 *  request. For onMount; returns what stops it. */
export function untilFresh(load: () => Promise<void>, done: () => boolean): () => void {
  let loading = false;
  const ask = async () => {
    if (loading) return;
    if (done()) { stop(); return; }
    loading = true;
    try { await load(); } finally { loading = false; }
    if (done()) stop();
  };
  const timer = setInterval(ask, AGAIN);
  window.addEventListener(RULES_CHANGED, ask);
  const stop = () => { clearInterval(timer); window.removeEventListener(RULES_CHANGED, ask); };
  ask();
  return stop;
}
