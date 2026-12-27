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

test("a block opened in the morning doesn't start from last night's answer", async () => {
  // The test before left the night's last answer behind; this one never gets one.
  const { Live } = await import("$lib/live.svelte");
  expect(new Live().data).not.toBeNull();
  const target = document.createElement("div");
  const component = mount(Blocked, { target });
  try {
    expect(target.textContent).toContain("is paused");
    expect(target.textContent).not.toContain("in the Bank");
  } finally {
    await unmount(component);
  }
});
