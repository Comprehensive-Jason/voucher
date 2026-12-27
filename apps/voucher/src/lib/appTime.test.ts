import { expect, test, vi } from "vitest";
import type { AppDays } from "$core/types";
import { appTime } from "./appTime.svelte";

const api = vi.hoisted(() => ({ ledger: vi.fn<(method: string, path: string) => Promise<AppDays>>() }));
vi.mock("$core/api", () => api);

const hours = Array<number>(24).fill(1);
const answer = (pkg: string): AppDays => ({ days: { "2026-12-01": { [pkg]: hours } }, apps: { [pkg]: { label: pkg } }, first: "2026-12-01" });

test("a newly connected Ledger shows none of the last one's app time, and is asked for its own", async () => {
  api.ledger.mockResolvedValue(answer("old"));
  appTime.need("2026-12-01", "2026-12-01", "2026-12-02");
  await vi.waitFor(() => expect(appTime.answered(["2026-12-01"])).toBe(true));
  let late = (_: AppDays) => {};
  api.ledger.mockReturnValueOnce(new Promise((resolve) => { late = resolve; }));
  const loading = appTime.fetch("2026-12-01", "2026-12-01");

  appTime.forget();
  late(answer("old"));
  await loading;
  expect(appTime.days).toEqual({});
  expect(appTime.first).toBeUndefined();
  expect(appTime.answered(["2026-12-01"])).toBe(false);

  api.ledger.mockResolvedValue(answer("new"));
  appTime.need("2026-12-01", "2026-12-01", "2026-12-02");
  await vi.waitFor(() => expect(Object.keys(appTime.apps)).toEqual(["new"]));
});
