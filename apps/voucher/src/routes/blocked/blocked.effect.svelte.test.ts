// @vitest-environment happy-dom
import { expect, test, vi } from "vitest";
import { mount, unmount } from "svelte";
import Blocked from "./+page.svelte";

vi.mock("$app/state", () => ({ page: { url: new URL("https://example.org/blocked") } }));
vi.mock("$app/navigation", () => ({ goto: vi.fn() }));
vi.mock("$core/api", () => ({ inTauri: false, ledger: async () => ({ settings: { blocklists: {} } }), LEDGER_CHANGED: "changed" }));
vi.mock("$lib/device", () => ({
  deviceUsage: async () => ({ attempts: [] }),
  today: async () => ({ curfewActive: true, curfewEnd: "06:00", revision: "night" }),
  nextToday: async () => ({ curfewActive: false, bank: 0, bankLimit: 5, revision: "morning" }),
}));

test("the open phone block follows the Ledger out of Curfew", async () => {
  const target = document.createElement("div");
  const component = mount(Blocked, { target });
  try {
    await vi.waitFor(() => expect(target.textContent).toContain("0 of 5 in the Bank"));
  } finally {
    await unmount(component);
  }
});
