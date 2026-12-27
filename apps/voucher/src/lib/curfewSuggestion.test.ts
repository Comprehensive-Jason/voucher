import { expect, test } from "vitest";
import type { Context } from "$core/insights/context";
import { shiftFindings } from "$core/insights/shifts";
import { suggest } from "$core/insights/suggest";
import type { DayTotal, Settings } from "$core/types";

test.each([20, 18])("extra Distraction starting at %i suggests an earlier Curfew only when it runs up to Curfew", (hour) => {
  const days = Array.from({ length: 35 }, (_, i): DayTotal => {
    const day = new Date(Date.UTC(2026, 0, i + 1)).toISOString().slice(0, 10);
    return {
      day, earned: 0, redeemed: 0, goal_met: false, reported: true,
      used: { games: i < 28 ? 0 : 120 },
      distraction_spans: i < 28 ? [] : [[`${day}T${hour}:00:00Z`, `${day}T${hour + 2}:00:00Z`]],
    };
  });
  const ctx: Context = {
    days, today: "2026-02-05", current: null, timeZone: "UTC", dayStart: 360, curfewStart: 1320,
    blocklists: {}, markers: [], pending: [], experiments: [],
    settings: { curfew_start: "22:00:00", curfew_end: "06:00:00" } as Settings,
  };
  const shifts = shiftFindings(ctx);
  expect(shifts.map((f) => f.id)).toEqual(["shift:distraction"]);
  expect(suggest(shifts, ctx)[0].suggestion?.text).toBe(hour === 20 ? "Curfew at 21:30" : undefined);
});
