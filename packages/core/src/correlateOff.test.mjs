// Checks when correlateOff.ts starts, keeps, and lets go of its worker, with
// a stand-in Worker and a clock moved by hand. The repo has no JS test
// runner, so this uses Node's own (24 or newer, which reads .ts by itself).
// It's .mjs so the app's type check and import check leave it alone.
// Run: node --test packages/core/src/correlateOff.test.mjs
import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";

// Core's imports leave out ".ts", which Vite fills in and Node doesn't.
registerHooks({
  resolve: (spec, context, next) => next(/^\.\/\w+$/.test(spec) ? `${spec}.ts` : spec, context),
});
const { correlateRequest } = await import("./correlate.ts");

const FIRST_ANSWER_MS = 8000, IDLE_MS = 10_000;

/** Thirty Days where a workout goes with more earned, so the answer isn't an empty list. */
const days = Array.from({ length: 30 }, (_, i) => new Date(Date.UTC(2026, 0, 1 + i)).toISOString().slice(0, 10));
const request = {
  days,
  drivers: [{ id: "workout", did: days.map((_, i) => (i % 5 < 2 ? 1 : 0)) }],
  outcomes: [{ id: "earned", values: days.map((_, i) => (i % 5 < 2 ? 100 : 50) + (i % 3)) }],
  breaks: [],
  skipped: [],
};
const expected = correlateRequest(request);

/** Every Worker made in this test, oldest first. It answers only when told to. */
let made;
class StandIn {
  asked = [];
  terminated = false;
  constructor() { made.push(this); }
  postMessage(m) { assert.ok(!this.terminated, "asked a worker that was let go"); this.asked.push(m); }
  terminate() { this.terminated = true; }
  answer() { const { id, request } = this.asked.shift(); this.onmessage({ data: { id, tested: correlateRequest(request) } }); }
  fail() { this.onerror({ preventDefault() {} }); }
}

let correlateOff, copy = 0;
beforeEach(async (t) => {
  made = [];
  globalThis.Worker = StandIn;
  t.mock.method(console, "warn", () => {});
  t.mock.timers.enable({ apis: ["setTimeout"] });
  // A fresh copy each time, since the module keeps its worker between calls.
  ({ correlateOff } = await import(`./correlateOff.ts?copy=${++copy}`));
});

/** Ask, have the newest worker answer, and check the answer. */
async function askAndAnswer() {
  const p = correlateOff(request);
  made.at(-1).answer();
  assert.deepEqual(await p, expected);
}

test("the sample request finds something to compare", () => assert.ok(expected.length > 0));

test("lets the worker go once it has been idle", async (t) => {
  await askAndAnswer();
  t.mock.timers.tick(IDLE_MS - 1);
  assert.equal(made[0].terminated, false);
  t.mock.timers.tick(1);
  assert.equal(made[0].terminated, true);
});

test("a second question within the idle window keeps the worker, and starts the wait over", async (t) => {
  await askAndAnswer();
  t.mock.timers.tick(IDLE_MS - 1);
  const p = correlateOff(request);
  t.mock.timers.tick(IDLE_MS * 3); // A long answer isn't idling.
  assert.equal(made[0].terminated, false);
  made[0].answer();
  assert.deepEqual(await p, expected);
  t.mock.timers.tick(IDLE_MS - 1);
  assert.equal(made[0].terminated, false);
  t.mock.timers.tick(1);
  assert.equal(made[0].terminated, true);
  assert.equal(made.length, 1);
});

test("isn't idle while another question is waiting", async (t) => {
  const a = correlateOff(request), b = correlateOff(request);
  made[0].answer();
  await a;
  t.mock.timers.tick(IDLE_MS * 2);
  assert.equal(made[0].terminated, false);
  made[0].answer();
  assert.deepEqual(await b, expected);
});

test("starts a new worker for a question after the old one was let go", async (t) => {
  await askAndAnswer();
  t.mock.timers.tick(IDLE_MS);
  await askAndAnswer();
  assert.equal(made.length, 2);
  assert.equal(made[1].terminated, false);
  t.mock.timers.tick(IDLE_MS);
  assert.equal(made[1].terminated, true);
  await askAndAnswer();
  assert.equal(made.length, 3);
});

test("a restarted worker that never answers falls back, and the next question tries again", async (t) => {
  await askAndAnswer();
  t.mock.timers.tick(IDLE_MS);
  const p = correlateOff(request);
  t.mock.timers.tick(FIRST_ANSWER_MS);
  assert.equal(made[1].terminated, true);
  assert.deepEqual(await p, expected);
  await askAndAnswer();
  assert.equal(made.length, 3);
});

test("a crash answers what's waiting, and the next question tries again", async () => {
  await askAndAnswer();
  const a = correlateOff(request), b = correlateOff(request);
  made[0].fail();
  assert.deepEqual(await a, expected);
  assert.deepEqual(await b, expected);
  await askAndAnswer();
  assert.equal(made.length, 2);
});

test("three failures in a row end the tries, and an answer starts the count over", async () => {
  const fail = async () => { const p = correlateOff(request); made.at(-1).fail(); assert.deepEqual(await p, expected); };
  await askAndAnswer();
  await fail();
  await fail();
  await askAndAnswer();
  assert.equal(made.length, 3);
  await fail();
  await fail();
  await fail();
  assert.equal(made.length, 5);
  assert.deepEqual(await correlateOff(request), expected);
  assert.equal(made.length, 5);
});

test("a late error from a worker already let go leaves the new one alone", async (t) => {
  await askAndAnswer();
  t.mock.timers.tick(IDLE_MS);
  const p = correlateOff(request);
  made[0].fail();
  assert.equal(made[1].terminated, false);
  made[1].answer();
  assert.deepEqual(await p, expected);
});

test("where no worker ever answered, stays on the main thread", async (t) => {
  const p = correlateOff(request);
  t.mock.timers.tick(FIRST_ANSWER_MS);
  assert.deepEqual(await p, expected);
  assert.deepEqual(await correlateOff(request), expected);
  assert.equal(made.length, 1);
});

test("where workers can't be made, stays on the main thread", async () => {
  let tries = 0;
  globalThis.Worker = class { constructor() { tries++; throw new Error("no module workers"); } };
  assert.deepEqual(await correlateOff(request), expected);
  assert.deepEqual(await correlateOff(request), expected);
  assert.equal(tries, 1);
});
