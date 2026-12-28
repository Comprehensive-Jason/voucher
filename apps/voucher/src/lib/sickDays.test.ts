import { expect, test } from "vitest";
import { MEASURES, read } from "$core/beforeAfter";
import { evaluate, measureInfo, type Goal } from "$core/goals";
import { comparedDays } from "$core/goodDays";
import type { Context } from "$core/insights/context";
import { experimentFindings, judge } from "$core/insights/experiments";
import { lapseFindings } from "$core/insights/lapses";
import { goalFitFindings, lateFindings } from "$core/insights/patterns";
import { shiftFindings } from "$core/insights/shifts";
import { goalRuns, rollingDays } from "$core/trends";
import type { Experiment } from "$core/insights/types";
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

test("a sick Day is unknown to every other goal, by the Day and by the week", () => {
  // 2026-01-05 is a Monday; its week has two sick Days, and the next week four.
  const days = history("mmmm" + "mmSmmsm" + "SSSSmmm" + "m");
  const goal: Goal = { id: "g", measure: "vouchers", direction: "at_most", target: 3, period: "day", daily: false, created_at: "2026-01-01T06:00:00Z" };
  const info = measureInfo("vouchers", {})!;
  const cells = (g: Goal) => evaluate(g, days, info, { timeZone: "UTC" }).periods;
  expect(cells(goal).slice(4, 11).map((p) => p.cell)).toEqual(["missed", "missed", "none", "missed", "missed", "none", "missed"]);
  const weeks = cells({ ...goal, direction: "at_least", target: 80, period: "week" });
  expect(weeks[1]).toMatchObject({ value: 80, cell: "met" });
  // Too few Days left to say.
  expect(weeks[2]).toMatchObject({ value: null, cell: "none" });
});

test("Before and after leaves sick Days out of every measure", () => {
  expect(read(MEASURES.find((m) => m.id === "earned")!, history("mSsm"))).toBe(16);
  expect(read(MEASURES.find((m) => m.id === "earned")!, history("ss"))).toBeNull();
});

test("Insights take nothing from a sick Day", () => {
  const compared = history("mxsmx").map((d) => ({ ...d, hours: [1] }));
  expect(comparedDays(compared).map((d) => d.day)).toEqual(["2026-01-01", "2026-01-02", "2026-01-04"]);

  // Four late evenings in the last week, one of them sick.
  const evenings = (days: string) => history(days).map((d, i) => ({
    ...d, distraction_spans: (i >= 3 && i <= 6 ? [[`${d.day}T21:00:00Z`, `${d.day}T21:30:00Z`]] : []) as [string, string][],
  }));
  const late = (days: string) => lateFindings({ days: evenings(days), timeZone: "UTC", dayStart: 360, curfewStart: 1320 } as unknown as Context).length;
  expect(late("mmmmmmm")).toBe(1);
  expect(late("mmmmsmm")).toBe(0);
});

test("a week of sick Days is no drop in Vouchers", () => {
  // Ordinary weeks that vary, then a last one.
  const ctx = (last: string) => ({
    days: history("mmmmxmmmmmxmmmmmmmxmmmmmxmmmmmmxmmmmxmmmmmmmmmxmm" + last).map((d) => ({ ...d, by_source: {} })),
    timeZone: "UTC", dayStart: 360, curfewStart: 1320, blocklists: {},
  }) as unknown as Context;
  const earned = (last: string) => shiftFindings(ctx(last)).some((f) => f.id === "shift:earned");
  expect(earned("xxxxxxx")).toBe(true);
  expect(earned("sssssss")).toBe(false);
  expect(earned("msmsmsm")).toBe(false);
});

test("sick Days don't stretch a finding's window back", () => {
  // Goal Days that went badly, all of them longer ago than the 56 Days it reads.
  const days = [...history("m".repeat(12)).map((d) => ({ ...d, verdict: "no" as const })), ...history("m".repeat(12) + "s".repeat(56)).slice(12)];
  expect(goalFitFindings({ days } as unknown as Context)).toEqual([]);
});

test("an Experiment measured on nothing but sick Days still ends, with no verdict", () => {
  // It starts on Day 15, settles for 3, and is measured for 14.
  const ctx = (measured: string) => ({
    days: history("mxmxmxmxmxmxmx" + "mmm" + measured), today: "2026-02-01", timeZone: "UTC", dayStart: 360, curfewStart: 1320, experiments: [e],
  }) as unknown as Context;
  const e = { id: 7, text: "a goal of 12", measure: "earned", start_day: "2026-01-15", settle_days: 3, measure_days: 14, undo: { DailyGoal: 16 }, status: "ready" } as unknown as Experiment;
  expect(judge(e, ctx("s".repeat(13)))).toBeNull(); // Its Days aren't in yet.
  expect(judge(e, ctx("s".repeat(14)))).toMatchObject({ title: "A goal of 12: no verdict", outcome: "unclear", back: "Go back to a goal of 16" });
  expect(experimentFindings(ctx("s".repeat(14)))).toMatchObject([{ experiment: 7, pill: { text: "No verdict" } }]);
  // The same for a measure that needs answers nobody gave while sick.
  const answers = { ...e, measure: "went_well" } as Experiment;
  const some = ctx("s".repeat(14));
  const well = { ...some, days: some.days.map((d) => (d.sick ? d : { ...d, verdict: "yes" as const })), experiments: [answers] };
  expect(judge(answers, well)).toMatchObject({ outcome: "unclear", compared: null });
  expect(experimentFindings(well)).toMatchObject([{ pill: { text: "No verdict" } }]);
  // Its sick Days undone after that, it still has its row, with Keep it and Go back.
  const undone = { ...well, days: well.days.map((d) => ({ ...d, sick: false })) };
  expect(experimentFindings(undone)).toMatchObject([{ experiment: 7, pill: { text: "No verdict" } }]);
  // Without sick Days, one with no answers yet keeps waiting for them.
  expect(judge(answers, ctx("m".repeat(14)))).toBeNull();
  // One other Day is enough to compare.
  expect(judge(e, ctx("s".repeat(13) + "m"))?.compared).toMatchObject({ b: 16 });
});

test("a rolling average runs level across sick Days", () => {
  expect(rollingDays(history("mmsmx"), (d) => d.earned, 2)).toEqual([16, 16, 16, 16, 9.5]);
  expect(rollingDays(history("ss"), (d) => d.earned, 7)).toEqual([0, 0]);
});
