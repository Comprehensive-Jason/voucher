import { afterEach, beforeEach, expect, test, vi } from "vitest";

const store = new Map<string, string>(), reload = vi.fn();
beforeEach(() => {
  store.clear(); reload.mockClear();
  vi.stubGlobal("sessionStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v), removeItem: (k: string) => store.delete(k) });
  vi.stubGlobal("location", { reload, search: "" });
});
afterEach(() => { vi.unstubAllGlobals(); vi.doUnmock("./Home.svelte"); });

/** The page as it starts after a reload, with the screen there or not. */
async function started(there: boolean) {
  vi.resetModules();
  vi.doMock("./Home.svelte", () => { if (!there) throw new Error("gone"); return { default: () => {} }; });
  const { homeView } = await import("./homeView.svelte");
  await homeView.load();
  return homeView;
}

test("a Today that never loads reloads the page three times, then stops until asked", async () => {
  for (let i = 0; i < 3; i++) { const v = await started(false); expect([v.failed, v.gaveUp]).toEqual([true, false]); v.reload(); }
  const v = await started(false);
  expect(v.gaveUp).toBe(true);
  v.reload(true);
  expect((await started(false)).gaveUp).toBe(false);
  expect(reload).toHaveBeenCalledTimes(4);
});

test("one that loads starts the count over", async () => {
  (await started(false)).reload();
  expect((await started(true)).view).not.toBeNull();
  expect(store.size).toBe(0);
});
