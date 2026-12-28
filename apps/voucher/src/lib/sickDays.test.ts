import { expect, test } from "vitest";
import { evaluate, measureInfo, type Goal } from "$core/goals";
import type { Context } from "$core/insights/context";
import { lapseFindings } from "$core/insights/lapses";
import { goalRuns } from "$core/trends";
import type { DayTotal } from "$core/types";

/** Days in a row from 2026-01-01: "m" met the goal, "x" missed it, and "s" and
 *  "S" are sick Days that missed and met it. */
const history = (days: string): DayTotal[] => [...days].map((c, i) => ({
  day: new Date(Date.UTC(2026, 0, i + 1)).toISOString().slice(0, 10),
  earned: "mS".includes(c) ? 16 : 3, goal: 16, redeemed: 0, goal_met: "mS".includes(c), sick: "sS".includes(c),
}));

test("a streak runs on across a sick Day, without counting it", () => {
  expect(goalRuns(history("mmsmx")).map((r) => r.length)).toEqual([3]);
  expect(goalRuns(history("mmSmx")).map((r) => r.length)).toEqual([3]);
  // The last goal Day ends it, not the sick Day after it.
  expect(goalRuns(history("mmsx"))).toEqual([{ length: 2, end: "2026-01-02" }]);
});

test("a sick Day is neither met nor missed for the Daily goal", () => {
  const daily: Goal = { id: "daily", measure: "vouchers", direction: "at_least", target: 16, period: "day", daily: true, created_at: "2026-01-01T06:00:00Z" };
  const info = measureInfo("vouchers", {})!;
  const r = evaluate(daily, history("mxsSmm"), info, { timeZone: "UTC" });
  expect(r.periods.map((p) => p.cell)).toEqual(["met", "missed", "none", "none", "met", "met"]);
});

test("a lapse doesn't count its sick Days", () => {
  const ctx = (days: string) => ({ days: history(days), today: "2026-01-31", current: null, markers: [] }) as unknown as Context;
  const run = (days: string) => lapseFindings(ctx(days)).map((f) => f.visual.kind === "squares" ? f.visual.run : 0);
  expect(run("mmxmmxmmxmmxxsxx")).toEqual(run("mmxmmxmmxmmxxxx"));
  expect(run("mmxmmxmmxmmxxxx").length).toBe(1);
});
