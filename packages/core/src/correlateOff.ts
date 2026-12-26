// correlate() runs in a Web Worker (correlate.worker.ts), one for the whole
// app, started when a card asks. It takes 10 to 40 ms on the tablet, which on
// the main thread lengthened every redraw that new history brings (the one
// after closing Rules, especially). Cards ask only when their history
// changes, and an idle worker holds about 5 MB, so it's let go once it has
// had nothing to do for IDLE_MS and started again by the next question.
//
// If the worker can't start (no module workers, the script won't load, or it
// never answers its first question), the same function runs on the main
// thread instead, so a card works either way and the answer is the same:
// correlate's shuffles are seeded from the Days. Where no worker has ever
// answered, that's for good. Where one has, only the questions waiting are
// answered that way, and the next one starts a worker again, until MAX_FAILED
// in a row have failed (its script is gone after an update, say).
//
// This file sits beside the worker because `new URL(..., import.meta.url)`
// takes a plain relative path: Vite bundles the worker from it, and an
// alias such as $lib wouldn't resolve there.
import { correlateRequest, type Request, type Tested } from "./correlate";

/** undefined: not running, so the next question starts one; null: unavailable, so the main thread does it. */
let worker: Worker | null | undefined;
/** Whether any worker has answered: workers run here, so one that fails later is worth starting again. */
let proven = false;
/** Whether the worker running now has answered: after that it's trusted however long it takes. */
let answered = false;
/** How many workers have failed since one last answered. */
let failed = 0;
let idle: ReturnType<typeof setTimeout> | undefined;
let sent = 0;
const waiting = new Map<number, { request: Request; resolve: (t: Tested[]) => void }>();
/** How long a worker's first answer may take before it's given up on. */
const FIRST_ANSWER_MS = 8000;
/** How long the worker is kept with nothing to do. */
const IDLE_MS = 10_000;
/** How many failures in a row end the tries. */
const MAX_FAILED = 3;

function stopWorker(next: null | undefined) {
  clearTimeout(idle);
  worker?.terminate();
  worker = next;
}

function giveUp() {
  if (worker) console.warn("What goes with a good Day: the worker didn't answer, so it compares on the main thread");
  stopWorker(proven && ++failed < MAX_FAILED ? undefined : null);
  for (const [id, w] of waiting) { waiting.delete(id); w.resolve(correlateRequest(w.request)); }
}

function startWorker(): Worker | null {
  if (worker !== undefined) return worker;
  let w: Worker;
  try {
    w = new Worker(new URL("./correlate.worker.ts", import.meta.url), { type: "module" });
  } catch {
    return (worker = null);
  }
  answered = false;
  w.onmessage = (e: MessageEvent<{ id: number; tested: Tested[] }>) => {
    const asked = waiting.get(e.data.id);
    if (!asked || worker !== w) return;
    proven = answered = true;
    failed = 0;
    waiting.delete(e.data.id);
    if (!waiting.size) idle = setTimeout(() => stopWorker(undefined), IDLE_MS);
    asked.resolve(e.data.tested);
  };
  // A late error from a worker already let go says nothing about the one running now.
  w.onerror = (e) => { e.preventDefault(); if (worker === w) giveUp(); };
  w.onmessageerror = () => { if (worker === w) giveUp(); };
  return (worker = w);
}

/** correlate() off the main thread, or on it when the worker can't be had. */
export function correlateOff(request: Request): Promise<Tested[]> {
  clearTimeout(idle);
  const w = startWorker();
  if (!w) return Promise.resolve(correlateRequest(request));
  return new Promise((resolve) => {
    const id = ++sent;
    waiting.set(id, { request, resolve });
    if (!answered) setTimeout(() => { if (!answered && worker === w) giveUp(); }, FIRST_ANSWER_MS);
    try { w.postMessage({ id, request }); } catch { giveUp(); }
  });
}
