import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DaySummary } from "$core/types";
import { KEPT, pastDays } from "./pastDays.svelte";

const api = vi.hoisted(() => ({ ledger: vi.fn<(method: string, path: string) => Promise<DaySummary>>() }));
vi.mock("$core/api", () => api);

/** The Day a request is for. */
const asked = () => api.ledger.mock.calls.map(([, path]) => path.replace("/day?date=", ""));
const answer = (path: string, earned = 1) => ({ day: path.slice(-3), earned }) as DaySummary;
const name = (i: number) => `d${String(i).padStart(2, "0")}`;
let close: (() => void)[] = [];
const open = (view: () => string[]) => { const shut = pastDays.open(view); close.push(shut); return shut; };

beforeEach(() => { api.ledger.mockReset().mockImplementation(async (_, path) => answer(path)); });
afterEach(() => { for (const shut of close) shut(); close = []; });

test("two graphs on one Day ask for it once, also while it's on its way", async () => {
  open(() => ["d01"]); open(() => ["d01"]);
  await Promise.all([pastDays.load("d01"), pastDays.load("d01"), pastDays.load("d01")]);
  await pastDays.load("d01");
  expect(asked()).toEqual(["d01"]);
  expect(pastDays.get("d01")?.earned).toBe(1);
});

test("past the limit the longest unused Day goes, never one in view", async () => {
  open(() => ["d00"]);
  for (let i = 0; i < KEPT; i++) await pastDays.load(name(i));
  await pastDays.load("d01"); // passed again, so d02 is the longest unused
  await pastDays.load("new");
  expect(pastDays.get("d00")).toBeDefined();
  expect(pastDays.get("d01")).toBeDefined();
  expect(pastDays.get("d02")).toBeUndefined();
  expect(pastDays.get("d03")).toBeDefined();
  api.ledger.mockClear();
  await pastDays.load("d02"); await pastDays.load("d00");
  expect(asked()).toEqual(["d02"]);
});

test("a Day in one graph's view stays while the other goes far back", async () => {
  let there = "d00";
  open(() => ["d00"]); open(() => [there]);
  await pastDays.load("d00");
  for (let i = 1; i <= KEPT * 3; i++) { there = `b${i}`; await pastDays.load(there); expect(pastDays.get("d00")).toBeDefined(); }
  expect(Array.from({ length: KEPT * 3 }, (_, i) => pastDays.get(`b${i + 1}`)).filter(Boolean)).toHaveLength(KEPT - 1);
});

test("one that fails can be asked for again", async () => {
  open(() => ["d01"]);
  api.ledger.mockRejectedValueOnce(new Error("Can't reach the Ledger"));
  await pastDays.load("d01");
  expect(pastDays.get("d01")).toBeUndefined();
  await pastDays.load("d01");
  expect(pastDays.get("d01")).toBeDefined();
});

test("one that fails is asked for again by itself, later each time, but only while it's in view", async () => {
  vi.useFakeTimers();
  try {
    let there = "d01";
    open(() => [there]);
    api.ledger.mockRejectedValue(new Error("Can't reach the Ledger"));
    await pastDays.load("d01");
    await vi.advanceTimersByTimeAsync(3_000);
    expect(asked()).toHaveLength(2);
    await vi.advanceTimersByTimeAsync(5_000);
    expect(asked()).toHaveLength(2);
    api.ledger.mockImplementation(async (_, path) => answer(path));
    await vi.advanceTimersByTimeAsync(1_000);
    expect(pastDays.get("d01")).toBeDefined();
    api.ledger.mockClear().mockRejectedValue(new Error("Can't reach the Ledger"));
    await pastDays.load("d02");
    await vi.advanceTimersByTimeAsync(120_000);
    expect(asked()).toEqual(["d02"]);
  } finally { vi.useRealTimers(); }
});

test("a graph that opens while a Day is on its way has it asked for once more after", async () => {
  open(() => ["d01"]);
  let old = (_: DaySummary) => {};
  api.ledger.mockReturnValueOnce(new Promise((resolve) => { old = resolve; }));
  const loading = pastDays.load("d01");
  open(() => ["d01"]);
  pastDays.load("d01");
  api.ledger.mockImplementation(async (_, path) => answer(path, 2));
  old(answer("d01", 1));
  await loading;
  expect(asked()).toEqual(["d01", "d01"]);
  expect(pastDays.get("d01")?.earned).toBe(2);
});

test("a night seen counts after its Day has gone, until the graphs close", async () => {
  const shut = open(() => ["now"]);
  api.ledger.mockImplementationOnce(async (_, path) => ({ ...answer(path), sleep: {} }) as DaySummary);
  await pastDays.load("night");
  for (let i = 0; i < KEPT; i++) await pastDays.load(name(i));
  expect(pastDays.get("night")).toBeUndefined();
  expect(pastDays.slept).toBe(true);
  shut();
  expect(pastDays.slept).toBe(false);
});

test("a graph that opens beside another has Days asked for again, which show meanwhile", async () => {
  open(() => ["d01"]);
  await pastDays.load("d01");
  open(() => ["d01"]);
  api.ledger.mockImplementation(async (_, path) => answer(path, 2));
  const again = pastDays.load("d01");
  expect(pastDays.get("d01")?.earned).toBe(1);
  await again;
  expect(pastDays.get("d01")?.earned).toBe(2);
});

test("once no graph is open nothing is kept, nor a late answer, which may be the last Ledger's", async () => {
  const shut = open(() => ["d01"]);
  await pastDays.load("d01");
  let late = (_: DaySummary) => {};
  api.ledger.mockReturnValueOnce(new Promise((resolve) => { late = resolve; }));
  const loading = pastDays.load("d02");
  shut();
  open(() => ["d01"]);
  const mine = pastDays.load("d02"); // the new Ledger is asked, not waited for on the old answer
  late(answer("d02", 9));
  await Promise.all([loading, mine]);
  expect(pastDays.get("d01")).toBeUndefined();
  expect(pastDays.get("d02")?.earned).toBe(1);
});
