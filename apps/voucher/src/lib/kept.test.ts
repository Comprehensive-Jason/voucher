import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { forgetKept, keptNow, retrying } from "./kept";

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); });

test("an answer from the last Ledger can't land after another is connected", () => {
  const during = keptNow();
  forgetKept();
  during.history = [];
  expect(keptNow().history).toBeNull();
});

test("a failed load is tried again soon, then less and less often, then left to the poll", () => {
  const load = vi.fn();
  const again = retrying(load);
  again.start();
  const waits: number[] = [];
  for (let i = 0; i < 6; i++) {
    const before = load.mock.calls.length;
    again.failed();
    let s = 0;
    while (load.mock.calls.length === before && s < 120) { vi.advanceTimersByTime(1000); s++; }
    waits.push(s);
  }
  expect(waits).toEqual([3, 6, 12, 24, 48, 120]); // 120: never asked
});

test("one that works, or a screen that closes, stops the retry", () => {
  const load = vi.fn();
  const again = retrying(load);
  const stop = again.start();
  again.failed(); again.worked(); vi.advanceTimersByTime(60_000);
  again.failed(); stop(); vi.advanceTimersByTime(60_000);
  again.failed(); vi.advanceTimersByTime(60_000); // a load that was on its way
  expect(load).not.toHaveBeenCalled();
});
