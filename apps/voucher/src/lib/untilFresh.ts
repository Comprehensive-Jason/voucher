import { RULES_CHANGED } from "$core/api";

/** How long to wait before asking a Ledger that didn't answer again. */
const AGAIN = 3000;

/** Runs `load` now, then again every few seconds, and as soon as the Ledger
 *  notice's Retry gets through, until `done`: an editor drawn from a saved
 *  copy takes no taps before that, so it mustn't wait forever after one failed
 *  request. Out of sight, the editor's copy ages, for days maybe (Voucher
 *  keeps its page while closed), so in sight again it calls `aged` and starts
 *  over: `load` should drop an answer it asked for before that. For onMount;
 *  returns what stops it. */
export function untilFresh(load: () => Promise<void>, done: () => boolean, aged: () => void): () => void {
  let loading = false, again = false;
  let timer: ReturnType<typeof setInterval> | undefined;
  const ask = async () => {
    if (loading) { again = true; return; }
    if (done()) { rest(); return; }
    loading = true; again = false;
    try { await load(); } finally { loading = false; }
    if (done()) rest();
    else if (again && timer) ask();
  };
  const rest = () => { clearInterval(timer); timer = undefined; window.removeEventListener(RULES_CHANGED, ask); };
  const start = () => {
    rest();
    timer = setInterval(ask, AGAIN);
    window.addEventListener(RULES_CHANGED, ask);
    ask();
  };
  const seen = () => {
    if (document.visibilityState !== "visible") return;
    aged();
    start();
  };
  document.addEventListener("visibilitychange", seen);
  start();
  return () => { rest(); document.removeEventListener("visibilitychange", seen); };
}
