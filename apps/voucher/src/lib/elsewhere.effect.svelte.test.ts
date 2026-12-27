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

test("Markers: an answer from before a Marker was removed doesn't bring it back", async () => {
  const { notes } = await import("$core/notes.svelte");
  notes.load(); waiting[0].answer([marker("one")]); await settle();
  notes.refresh(); notes.remove("x");
  waiting[2].answer([]); await settle();
  waiting[1].answer([marker("one")]); await settle();
  expect(notes.markers).toEqual([]);
});

test("Insights: a refresh during a dismissal doesn't flash it back, and a later one shows another device's", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  insights.load(); waiting[0].answer(state()); await settle();
  insights.state = state("a"); // as the card does, at once
  insights.dismiss({ id: "a", kind: "k", value: 0 } as unknown as Finding);
  insights.refresh(); waiting[2].answer(state()); await settle();
  expect(Object.keys(insights.state.dismissed)).toEqual(["a"]);
  waiting[1].answer(state("a").dismissed); await settle();
  insights.refresh(); waiting[3].answer(state("a", "b")); await settle();
  expect(Object.keys(insights.state.dismissed)).toEqual(["a", "b"]);
});

test("Insights: a Ledger that answered before still keeps Insights when it's out of reach", async () => {
  const { insights } = await import("$core/insights/store.svelte");
  insights.load(); waiting[0].answer(state("a")); await settle();
  insights.refresh(); waiting[1].fail(); await settle();
  expect(insights.kept).toBe(true);
  expect(Object.keys(insights.state.dismissed)).toEqual(["a"]);
});
