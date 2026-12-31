import { beforeEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ handlers: new Set<(e: { canGoBack: boolean }) => void>() }));
vi.mock("$core/api", () => ({ inTauri: true }));
vi.mock("@tauri-apps/api/app", () => ({
  onBackButtonPress: async (handler: (e: { canGoBack: boolean }) => void) => {
    tauri.handlers.add(handler);
    return { unregister: async () => { tauri.handlers.delete(handler); } };
  },
}));
import { closeOnBack } from "$core/back";

const pageBack = vi.fn();
const press = (canGoBack = true) => { for (const h of [...tauri.handlers]) h({ canGoBack }); };
const settle = () => new Promise((r) => setTimeout(r));

beforeEach(() => {
  pageBack.mockClear();
  vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Linux; Android 16)" });
  vi.stubGlobal("history", { back: pageBack });
});

test("Back closes the top layer only, then the one under it, then the page", async () => {
  const under = { on: true }, over = { on: true };
  const endUnder = closeOnBack({ open: () => under.on, close: () => (under.on = false) });
  const endOver = closeOnBack({ open: () => over.on, close: () => (over.on = false) });
  press();
  expect([under.on, over.on]).toEqual([true, false]);
  press();
  expect(under.on).toBe(false);
  expect(pageBack).not.toHaveBeenCalled();
  // Both are still sliding away.
  press();
  expect(pageBack).toHaveBeenCalledOnce();
  endOver();
  endUnder();
  await settle();
});

test("Back is Android's own again once nothing is open", async () => {
  const end = closeOnBack({ open: () => true, close: () => {} });
  expect(tauri.handlers.size).toBe(1);
  end();
  await settle();
  expect(tauri.handlers.size).toBe(0);
});

test("off Android nothing listens", () => {
  vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Windows NT 10.0)" });
  closeOnBack({ open: () => true, close: () => {} })();
  expect(tauri.handlers.size).toBe(0);
});
