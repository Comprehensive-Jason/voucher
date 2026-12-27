// Markers and Insights changed on another device show here at the next refresh.
import { beforeEach, expect, test, vi } from "vitest";
import type { Finding } from "$core/insights/types";

/** Requests waiting for their answers, oldest first. */
let waiting: { path: string; answer: (v: unknown) => void; fail: () => void }[] = [];
vi.mock("$core/api", async () => ({
  ...(await import("$core/sameAnswer")),
  ledger: (_: string, path: string) => new Promise((answer, no) => waiting.push({ path, answer, fail: () => no(new Error("out of reach")) })),
}));
const settle = () => new Promise((r) => setTimeout(r));
const marker = (text: string) => ({ at: "2026-10-11T12:00:00Z", text, rule: false });
const state = (...ids: string[]) => ({ dismissed: Object.fromEntries(ids.map((id) => [id, { at: "", kind: "", value: 0 }])), experiments: [] });

const finding = (id: string) => ({ id, kind: "k", value: 0 }) as unknown as Finding;
/** The oldest request waiting for this path, taken out of the line. */
const next = (path: string) => {
  const i = waiting.findIndex((w) => w.path.startsWith(path));
  expect(i, `a request for ${path}`).toBeGreaterThanOrEqual(0);
  return waiting.splice(i, 1)[0];
};
const asked = (path: string) => waiting.filter((w) => w.path.startsWith(path)).length;

beforeEach(() => { waiting = []; vi.resetModules(); });

test("Markers: nothing is asked before a card asks, then each refresh shows what's new", async () => {
  const { notes } = await import("$core/notes.svelte");
  notes.refresh();
  expect(waiting.length).toBe(0);
  notes.load(); waiting[0].answer([marker("one")]); await settle();
  const drawn = notes.markers;
  notes.refresh(); waiting[1].answer([marker("one")]); await settle();
  expect(notes.markers).toBe(drawn);
  notes.refresh(); waiting[2].answer([marker("one"), marker("two")]); await settle();
  expect(notes.markers.length).toBe(2);
  notes.refresh(); waiting[3].fail(); await settle();
  expect(notes.markers.length).toBe(2);
});

test("Markers: an answer from around a removal is asked for again, and doesn't bring the Marker back", async () => {
  const { notes } = await import("$core/notes.svelte");
  notes.load(); next("/markers").answer([marker("one")]); await settle();
  notes.refresh(); notes.remove("2026-10-11T12:00:00Z");
  next("/markers").answer([marker("one")]); await settle();
  expect(asked("/markers")).toBe(0); // it waits for the removal
  next("/marker/remove").answer([]); await settle();
  expect(notes.markers).toEqual([]);
  next("/markers").answer([]); await settle();
  expect(notes.markers).toEqual([]);
});

test("Markers: one added stays when a removal from before it answers late", async () => {
  const { notes } = await import("$core/notes.svelte");
  const b = { ...marker("two"), at: "2026-10-11T13:00:00Z" };
  notes.load(); next("/markers").answer([marker("one")]); await settle();
  notes.remove("2026-10-11T12:00:00Z");
  const removed = next("/marker/remove");
  const added = notes.add("two"); next("/marker").answer(b); await settle();
  removed.answer([]); await settle();
  next("/markers").answer([b]); await added;
  expect(notes.markers).toEqual([b]);
});

test("Insights: a refresh during a dismissal doesn't flash it back, and a later one shows another device's", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  const shown = () => Object.keys(insights.state.dismissed);
  insights.load(); next("/insights").answer(state()); await settle();
  insights.refresh(); insights.dismiss(finding("a"));
  expect(shown()).toEqual(["a"]);
  next("/insights").answer(state()); await settle();
  expect(shown()).toEqual(["a"]);
  next("/insights/dismiss").answer({}); await settle();
  expect(shown()).toEqual(["a"]);
  next("/insights").answer(state("a", "b")); await settle();
  expect(shown()).toEqual(["a", "b"]);
});

test("Insights: two dismissals at once don't undo each other, whichever answers first or fails", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  const shown = () => Object.keys(insights.state.dismissed).sort();
  insights.load(); next("/insights").answer(state()); await settle();
  insights.dismiss(finding("a")); insights.dismiss(finding("b"));
  const a = next("/insights/dismiss"), b = next("/insights/dismiss");
  b.answer(state("a", "b").dismissed); await settle();
  expect(shown()).toEqual(["a", "b"]);
  a.answer(state("a").dismissed); await settle();
  expect(shown()).toEqual(["a", "b"]);
  const refused = insights.dismiss(finding("c")).catch(() => "refused");
  insights.dismiss(finding("d"));
  const c = next("/insights/dismiss");
  next("/insights/dismiss").answer({}); await settle();
  c.fail(); expect(await refused).toBe("refused");
  expect(shown()).toEqual(["a", "b", "d"]);
});

test("Insights: an Experiment ended during a dismissal still shows as ended", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  insights.load(); next("/insights").answer(state()); await settle();
  insights.dismiss(finding("a"));
  const dismissal = next("/insights/dismiss");
  const ended = insights.end(1, true); next("/experiment/end").answer({}); await settle();
  dismissal.answer({}); await settle();
  next("/insights").answer({ ...state("a"), experiments: [{ id: 1, status: "kept" }] }); await ended;
  expect(insights.state.experiments[0].status).toBe("kept");
});

test("Insights: a Ledger that answered before still keeps Insights when it's out of reach", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  insights.load(); next("/insights").answer(state("a")); await settle();
  insights.refresh(); next("/insights").fail(); await settle();
  expect(insights.kept).toBe(true);
  expect(Object.keys(insights.state.dismissed)).toEqual(["a"]);
});

test("Insights: a newly connected Ledger starts from nothing, whatever the last one still answers", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  insights.load(); next("/insights").answer(state("a")); await settle();
  insights.refresh(); insights.dismiss(finding("b"));
  const late = next("/insights"), dismissal = next("/insights/dismiss");
  insights.forget();
  expect(insights.state).toEqual(state());
  dismissal.answer({}); late.answer(state("a")); await settle();
  expect(insights.state).toEqual(state());
  insights.refresh(); next("/insights").fail(); await settle();
  expect(insights.kept).toBe(false); // an older Ledger, without Insights
});

test("An answer that comes while a page slides shows once it has landed", async () => {
  const { notes } = await import("$core/notes.svelte");
  const { sheet } = await import("$core/sheet.svelte");
  notes.load(); sheet.moving = true;
  next("/markers").answer([marker("one")]); await settle();
  expect(notes.markers).toEqual([]);
  sheet.end();
  await vi.waitFor(() => expect(notes.markers.length).toBe(1));
});

test("Markers: asked afresh during a read, one more follows it, and one that fails takes nothing away", async () => {
  const { notes } = await import("$core/notes.svelte");
  notes.load(); next("/markers").answer([]); await settle();
  const added = notes.add("one"); next("/marker").answer(marker("one")); await settle();
  for (let i = 0; i < 100; i++) notes.refresh();
  expect(asked("/markers")).toBe(1);
  next("/markers").answer([marker("one")]); await added;
  expect(notes.markers.length).toBe(1);
  await settle(); next("/markers").fail(); await settle();
  expect(notes.markers.length).toBe(1);
  expect(waiting.length).toBe(0);
});

test("Markers: a newly connected Ledger is asked, and the last one's read ends there", async () => {
  const { notes } = await import("$core/notes.svelte");
  notes.load(); notes.refresh();
  const late = next("/markers");
  notes.forget(); notes.load();
  const now = next("/markers");
  late.answer([marker("old")]); await settle();
  expect(notes.markers).toEqual([]);
  expect(asked("/markers")).toBe(0);
  now.answer([marker("new")]); await settle();
  expect(notes.markers[0].text).toBe("new");
});

test("Insights: the last Ledger's dismissal doesn't end the same one on a new Ledger", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  insights.dismiss(finding("a")); const old = next("/insights/dismiss");
  insights.forget(); insights.dismiss(finding("a"));
  old.answer({}); await settle();
  expect(Object.keys(insights.state.dismissed)).toEqual(["a"]);
});

test("Nothing changes under a second slide either, nor when a change goes through during one", async () => {
  const { notes } = await import("$core/notes.svelte");
  const { sheet } = await import("$core/sheet.svelte");
  notes.load(); next("/markers").answer([marker("one")]); await settle();
  notes.remove("2026-10-11T12:00:00Z"); sheet.moving = true;
  next("/marker/remove").answer([]); await settle();
  sheet.end(); sheet.moving = true; // another starts before the screen has a moment
  await new Promise((r) => setTimeout(r, 120));
  expect(notes.markers.length).toBe(1);
  sheet.end();
  await vi.waitFor(() => expect(notes.markers).toEqual([]));
});

test("Markers: asked just as one read ends, only the one already due follows", async () => {
  const { notes } = await import("$core/notes.svelte");
  notes.load().then(() => notes.refresh()); notes.refresh();
  next("/markers").answer([]); await settle();
  expect(asked("/markers")).toBe(1);
  next("/markers").answer([marker("one")]); await settle();
  expect(notes.markers.length).toBe(1);
  expect(waiting.length).toBe(0);
});

test("Goals survive a failed refresh after the Ledger has returned a list", async () => {
  const { goals, dailyGoal } = await import("$core/goals.svelte");
  const list = [dailyGoal(5), { ...dailyGoal(3), id: "extra", daily: false }];
  const first = goals.load(true, 5);
  next("/goals").answer(list);
  await first;
  const refresh = goals.load(true, 5);
  next("/goals").fail();
  await refresh;
  expect(goals.list).toEqual(list);
  expect(goals.kept).toBe(true);
});
