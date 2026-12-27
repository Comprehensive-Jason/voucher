import { expect, test } from "vitest";
import { sameAnswer } from "$core/sameAnswer";

const byText = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v));

/** The same made-up numbers every run. */
function dice(seed: number) {
  return (sides: number) => { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return (seed >> 8) % sides; };
}
const LEAVES = [null, true, false, 0, 1, -3, 1.5, "", "0", "null", "a", "é", "2026-10-11"];
const KEYS = ["a", "b", "c", "10", "2", "length", "__proto_", "used", ""];
/** Any plain answer, `depth` levels at most. */
function made(roll: (sides: number) => number, depth: number): unknown {
  const kind = depth ? roll(4) : 0;
  if (kind < 2) return LEAVES[roll(LEAVES.length)];
  if (kind === 2) return Array.from({ length: roll(4) }, () => made(roll, depth - 1));
  return Object.fromEntries(Array.from({ length: roll(5) }, () => [KEYS[roll(KEYS.length)], made(roll, depth - 1)]));
}
/** `v` with one thing in it changed somewhere, in place. */
function changedOnce(roll: (sides: number) => number, v: unknown): unknown {
  if (!v || typeof v !== "object" || !roll(3)) return made(roll, 1);
  const o = v as Record<string, unknown>, ks = Object.keys(o);
  if (!ks.length) return Array.isArray(v) ? [null] : { a: null };
  const k = ks[roll(ks.length)];
  if (Array.isArray(v)) { if (roll(3)) v[Number(k)] = changedOnce(roll, v[Number(k)]); else v.splice(Number(k), 1); return v; }
  if (roll(3)) { o[k] = changedOnce(roll, o[k]); return o; }
  const was = o[k];
  delete o[k];
  if (roll(2)) o[k] = was; // the same keys, in another order
  return o;
}

test("agrees with comparing as text, on all kinds of answers", () => {
  const roll = dice(7);
  let same = 0, different = 0;
  for (let i = 0; i < 20_000; i++) {
    const a = made(roll, 4), b = roll(4) ? changedOnce(roll, copy(a)) : copy(a);
    const text = byText(a, b);
    if (sameAnswer(a, b) !== text || sameAnswer(b, a) !== text) expect.fail(`${JSON.stringify(a)} and ${JSON.stringify(b)}: as text, ${text}`);
    if (text) same++; else different++;
  }
  expect(same).toBeGreaterThan(3000);
  expect(different).toBeGreaterThan(3000);
});

test("notices a change anywhere in a history", () => {
  const day = (n: number) => ({ day: `Day ${n}`, earned: n, by_source: { anki: 1, coding: n }, sleep: n % 3 ? { asleep: 400 + n, spans: [["a", "b"]] } : null, hours: [0, n, 2] });
  const days = () => Array.from({ length: 200 }, (_, n) => day(n));
  expect(sameAnswer(days(), days())).toBe(true);
  for (const n of [0, 100, 199]) {
    const next = days();
    next[n].hours[2] = 3;
    expect(sameAnswer(days(), next)).toBe(false);
  }
  expect(sameAnswer(days(), days().slice(1))).toBe(false);
  expect(sameAnswer(days(), [...days(), day(200)])).toBe(false);
});

test("keys count by name, by order, and by being there at all", () => {
  expect(sameAnswer({ a: 1, b: 2 }, { b: 2, a: 1 })).toBe(false);
  expect(sameAnswer({ a: 1 }, { a: 1, b: null })).toBe(false);
  expect(sameAnswer({ a: 1, b: null }, { a: 1 })).toBe(false);
  expect(sameAnswer({ a: { b: 1 }, c: 2 }, { a: { b: 1 }, d: 2 })).toBe(false);
  expect(sameAnswer({}, [])).toBe(false);
  expect(sameAnswer({ 0: 1 }, [1])).toBe(false);
});

test("nothing yet isn't the same as an answer of null", () => {
  expect(sameAnswer(null, undefined)).toBe(false);
  expect(sameAnswer(null, {})).toBe(false);
  expect(sameAnswer(null, null)).toBe(true);
});

test("values text can't hold are the same only when they are alike", () => {
  expect(sameAnswer([NaN, -0, undefined], [NaN, 0, undefined])).toBe(true);
  // As text these pairs are alike. A redraw for nothing is the safe side.
  expect(sameAnswer(NaN, null)).toBe(false);
  expect(sameAnswer({ a: undefined }, {})).toBe(false);
  // Neither has keys to compare.
  expect(sameAnswer(new Date(0), new Date(1))).toBe(false);
  expect(sameAnswer(new Map([[1, 2]]), new Map())).toBe(false);
});

test("a comparison that stops early leaves the next one right", () => {
  for (let i = 0; i < 50; i++) expect(sameAnswer({ a: { x: { y: 1 } }, b: 1 }, { a: { x: { y: 2 } }, b: 1 })).toBe(false);
  expect(sameAnswer({ a: { x: { y: 1 } }, b: 1 }, { a: { x: { y: 1 } }, b: 1 })).toBe(true);
});
