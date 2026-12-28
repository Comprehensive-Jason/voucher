// Things that keep happening, which a rule could answer: the Daily goal
// against the Curfew answers (goal Days that went badly, or missed Days that
// went well, as the Goal vs how the Day went card counts them). It isn't
// a comparison with chance, so its bars say how steadily it happens.
import { lateMinutes } from "../beforeAfter";
import { withoutSick } from "../trends";
import type { DayTotal } from "../types";
import { clamp, measureContext, type Context } from "./context";
import { goalFit, hhmm, late as lateSentence } from "./text";
import type { Finding } from "./types";

const RECENT = 14;
/** The Curfew answers looked at, as on the Goal vs how the Day went card. */
const ANSWERS = 56, MIN_ANSWERS = 4;

/** The Daily goal against how the Days went: one finding for whichever way it's off, if either. */
export function goalFitFindings(ctx: Context): Finding[] {
  const recent = withoutSick(ctx.days.slice(-ANSWERS));
  const answered = recent.filter((d) => d.verdict);
  const met = answered.filter((d) => d.goal_met), missed = answered.filter((d) => !d.goal_met);
  const bad = met.filter((d) => d.verdict === "no").length, good = missed.filter((d) => d.verdict !== "no").length;
  const cells = (d: DayTotal) => (!d.verdict ? (d.goal_met ? "met" : "missed") : d.goal_met ? (d.verdict === "no" ? "bad" : "met") : d.verdict === "no" ? "missed" : "good");
  const strip = recent.slice(-14).map(cells);
  const out: Finding[] = [];
  const make = (badGoalDays: boolean, hits: number, of: number): Finding => ({
    id: badGoalDays ? "pattern:goal-bad" : "pattern:goal-good",
    kind: "pattern",
    domain: "goal",
    sentence: goalFit(badGoalDays),
    size: clamp((hits / of) * 2, 0, 2),
    confidence: of >= 12 ? 3 : of >= 8 ? 2 : 1,
    pill: { text: `${hits} of ${of}`, tone: "worse" },
    visual: { kind: "squares", cells: strip, run: 0 },
    proof: {
      facts: [["Goal Days answered", String(met.length)], ["Of those that went badly", String(bad)], ["Missed Days answered", String(missed.length)], ["Of those that went well", String(good)]],
      note: badGoalDays
        ? "Goal Days often went badly: the goal may count the wrong work, or too little of it. The bars say how many answers this rests on."
        : "Missed Days often went well: the goal may ask too much. The bars say how many answers this rests on.",
    },
    value: hits / of,
    floor: 0.2,
  });
  if (met.length >= MIN_ANSWERS && bad / met.length >= 0.3) out.push(make(true, bad, met.length));
  else if (missed.length >= MIN_ANSWERS && good / missed.length >= 0.5) out.push(make(false, good, missed.length));
  return out;
}

/** Late Distraction (15 minutes or more in the hour before Curfew, or in
 *  it) on 4 or more of the last 7 Days whose Distraction times are known. */
export function lateFindings(ctx: Context): Finding[] {
  const mc = measureContext(ctx);
  const recent = ctx.days.slice(-RECENT);
  const late = recent.map((d) => d.sick ? null : lateMinutes(d, mc.lateFrom!, ctx.timeZone, ctx.dayStart / 60));
  const week = late.slice(-7).filter((m): m is number => m !== null);
  const days = week.filter((m) => m >= 15).length;
  if (week.length < 5 || days < 4) return [];
  const from = ctx.curfewStart - 60;
  return [{
    id: "pattern:late",
    kind: "pattern",
    domain: "distraction",
    sentence: lateSentence(hhmm(from), days, week.length),
    size: clamp(days / 5, 0, 1.6),
    confidence: days >= 6 ? 3 : days >= 5 ? 2 : 1,
    pill: { text: `${Math.round(week.reduce((a, b) => a + b, 0) / week.length)} min`, tone: "worse" },
    visual: { kind: "spark", values: late, week: 7, usual: 15, good: false },
    proof: {
      facts: [[`Days with 15 min or more after ${hhmm(from)}`, `${days} of ${week.length}`], ["A Day on average", `${Math.round(week.reduce((a, b) => a + b, 0) / week.length)} min`]],
      note: "Late Distraction is Distraction in the hour before Curfew, or in it on a device that wasn't enforcing. The bars say how steadily it happens.",
    },
    value: days,
    floor: 2,
    absolute: true,
  }];
}
