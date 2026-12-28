// Lapses: Days in a row without the Daily goal, longer than the usual lapse.
// A count, not a comparison with chance, so it has no bars. New bests aren't
// findings: they ask nothing of you. Voucher's Personal records card is their place.
import { dayLabel, shortDate } from "../time";
import { median, withoutSick } from "../trends";
import { clamp, type Context } from "./context";
import { lapse as sayLapse } from "./text";
import type { Finding } from "./types";

/** Days in a row without the Daily goal, up to the last finished Day, when
 *  it's 3 or more and longer than the usual finished lapse. */
export function lapseFindings(ctx: Context): Finding[] {
  const days = withoutSick(ctx.days);
  let run = 0;
  for (let i = days.length - 1; i >= 0 && !days[i].goal_met; i--) run++;
  if (run < 3 || run === days.length) return [];
  // Finished lapses: missed Days in a row after a goal Day, ended by one.
  const lapses: { length: number; end: string }[] = [];
  let n = 0, seenGoal = false;
  for (const d of days.slice(0, -run)) {
    if (d.goal_met) { if (n && seenGoal) lapses.push({ length: n, end: d.day }); n = 0; seenGoal = true; } else n++;
  }
  const usual = lapses.length >= 3 ? median(lapses.map((l) => l.length)) : 2;
  if (run <= usual) return [];
  const first = days[days.length - run].day;
  const longer = [...lapses].reverse().find((l) => l.length >= run);
  const last = days.slice(-10);
  return [{
    id: "lapse:goal", kind: "lapse", domain: "goal",
    sentence: sayLapse(dayLabel(first, ctx.today)),
    size: clamp(run / Math.max(1, usual) - 0.4, 0, 2.5), confidence: null,
    pill: { text: `${run} Days`, tone: "worse" },
    visual: { kind: "squares", cells: last.map((d) => (d.goal_met ? "met" : "missed")), run: Math.min(run, last.length) },
    proof: {
      facts: [["Missed in a row", `${run} Days`], ["Usual lapse", `${usual} ${usual === 1 ? "Day" : "Days"}`], ["As long or longer before", longer ? `ended ${shortDate(longer.end, ctx.today)}` : "never"]],
      note: "A lapse ends with the next goal Day. Habit strength shows how each one dents the habit.",
    },
    value: run, floor: 2, absolute: true,
  }];
}
