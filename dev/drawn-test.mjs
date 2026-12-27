#!/usr/bin/env node
// Checks which rows a long Trends card draws (apps/voucher/src/lib/panels/trends/drawn.ts):
// every row in view is always among them, with its spare rows, at any scroll
// position; a long list draws only a few; and Tab always has the next row to go to.
// Run with `node dev/drawn-test.mjs`.
import assert from "node:assert/strict";
import { drawnWithFocus, endDrawn, firstDrawn } from "../apps/voucher/src/lib/panels/trends/drawn.ts";

const OVER = 10, STEP = 4;
for (const pitch of [3, 17, 20.41, 24])
  for (const count of [0, 1, 5, 28, 183, 1100])
    for (const size of [0, 109, 260, 554]) {
      const most = Math.max(0, count * pitch - size);
      for (let at = 0; at <= most; at += pitch / 3 + most / 500) {
        const first = firstDrawn(at, pitch, count, OVER, STEP), end = endDrawn(at + size, pitch, count, OVER, STEP);
        const where = `pitch ${pitch}, ${count} rows, ${size} in view, scrolled ${at}`;
        assert(first >= 0 && end <= count && first <= end, `in range: ${where}`);
        assert(first <= Math.max(0, Math.floor(at / pitch) - OVER), `spare rows before: ${where}`);
        assert(end >= Math.min(count, Math.ceil((at + size) / pitch) + OVER), `spare rows after: ${where}`);
        assert(end - first <= Math.ceil(size / pitch) + 1 + 2 * (OVER + STEP), `only a few: ${where}`);
      }
    }

// A scroll position left over from a longer list still draws the end of this one.
assert(firstDrawn(9999, 17, 30, OVER) < endDrawn(10_259, 17, 30, OVER));
assert.equal(endDrawn(10_259, 17, 30, OVER), 30);
// Before the scroller is measured, the first rows.
assert.equal(firstDrawn(0, 17, 183, OVER), 0);
assert(endDrawn(0, 17, 183, OVER) >= OVER);
// Or the last ones, for a list that opens at its end (scrollView's fromEnd).
assert.equal(firstDrawn(Infinity, 17, 183, OVER), 183 - OVER);
assert.equal(endDrawn(Infinity, 17, 183, OVER), 183);
assert.equal(firstDrawn(Infinity, 17, 3, OVER), 0);
assert.equal(endDrawn(Infinity, 17, 0, OVER), 0);

// The ends, and the focused row with its neighbors, each once and in order.
assert.deepEqual(drawnWithFocus(10, 13, 100, -1), [0, 10, 11, 12, 99]);
assert.deepEqual(drawnWithFocus(10, 13, 100, 50), [0, 10, 11, 12, 49, 50, 51, 99]);
assert.deepEqual(drawnWithFocus(0, 3, 3, 0), [0, 1, 2]);
assert.deepEqual(drawnWithFocus(97, 100, 100, 99), [0, 97, 98, 99]);
assert.deepEqual(drawnWithFocus(0, 0, 0, -1), []);
console.log("Drawn rows: every row in view drawn, few others, and Tab's next row always there.");
