// An editor asks the Ledger until it has an answer, and again each time it
// comes back into sight, so a copy kept for days is never edited from.
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { untilFresh } from "./untilFresh";

let page: EventTarget & { visibilityState: string };
beforeEach(() => {
  vi.useFakeTimers();
  page = Object.assign(new EventTarget(), { visibilityState: "visible" });
  vi.stubGlobal("document", page);
  vi.stubGlobal("window", new EventTarget());
});
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

const show = (state: string) => { page.visibilityState = state; page.dispatchEvent(new Event("visibilitychange")); };

it("asks again until it's answered, and once more when it's seen again", async () => {
  let fresh = false, up = false;
  const load = vi.fn(async () => { if (up) fresh = true; });
  const stop = untilFresh(load, () => fresh, () => (fresh = false));
  await vi.advanceTimersByTimeAsync(3000);
  expect(load).toHaveBeenCalledTimes(2);
  up = true;
  await vi.advanceTimersByTimeAsync(3000);
  expect(fresh).toBe(true);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(load).toHaveBeenCalledTimes(3);

  // Hidden, nothing is asked. Seen again, it's old until the Ledger answers.
  show("hidden");
  await vi.advanceTimersByTimeAsync(60_000);
  expect(load).toHaveBeenCalledTimes(3);
  up = false;
  show("visible");
  expect(fresh).toBe(false);
  up = true;
  await vi.advanceTimersByTimeAsync(3000);
  expect(fresh).toBe(true);
  expect(load).toHaveBeenCalledTimes(5);

  stop();
  show("visible");
  expect(load).toHaveBeenCalledTimes(5);
});

it("asks nothing when a draft keeps what it has", async () => {
  const load = vi.fn(async () => {});
  const stop = untilFresh(load, () => true, () => {});
  show("visible");
  await vi.advanceTimersByTimeAsync(10_000);
  expect(load).not.toHaveBeenCalled();
  stop();
});

it("doesn't take an answer asked for before it was seen again", async () => {
  // The page's own rule: an answer asked for before the last `aged` is dropped.
  let fresh = false, seen = 0;
  const answers: (() => void)[] = [];
  const load = vi.fn(async () => {
    const asked = seen;
    await new Promise<void>((done) => answers.push(done));
    if (asked === seen) fresh = true;
  });
  const stop = untilFresh(load, () => fresh, () => { seen++; fresh = false; });
  show("hidden");
  show("visible");
  answers[0]();
  await vi.advanceTimersByTimeAsync(0);
  expect(fresh).toBe(false);
  // Asked again at once, not after the next few seconds.
  expect(load).toHaveBeenCalledTimes(2);
  answers[1]();
  await vi.advanceTimersByTimeAsync(0);
  expect(fresh).toBe(true);
  stop();
});
