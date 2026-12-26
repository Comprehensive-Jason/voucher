// A row holds its icon from an effect. The icon arriving must not run that
// effect again: its cleanup lets go of the icon, which over the limit drops
// the one just drawn.
import { flushSync } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { holdIcon, iconKey, icons, KEPT } from "./icons.svelte";

const phone = vi.hoisted(() => ({ onWindows: true, appIcon: vi.fn<(pkg: string) => Promise<string | null>>() }));
vi.mock("$lib/device", () => phone);

const PICTURE = "data:image/png;base64,AQID";
let revoked: string[];
const settle = async () => { await vi.advanceTimersByTimeAsync(0); flushSync(); };

beforeEach(() => {
  vi.useFakeTimers();
  revoked = [];
  let made = 0;
  vi.spyOn(URL, "createObjectURL").mockImplementation(() => `blob:${++made}`);
  vi.spyOn(URL, "revokeObjectURL").mockImplementation((url) => void revoked.push(url));
});
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });

it("keeps a mounted row's icon when it arrives late, with more than the limit on screen", async () => {
  phone.appIcon.mockResolvedValue(PICTURE);
  for (let i = 0; i < KEPT; i++) { holdIcon(`win:${i}`, 36); await settle(); }

  // Not found the first time, as for a Windows program that isn't running yet.
  phone.appIcon.mockResolvedValueOnce(null);
  holdIcon("win:late", 36)();
  await settle();
  await vi.advanceTimersByTimeAsync(5000);

  phone.appIcon.mockClear();
  let runs = 0;
  const unmount = $effect.root(() => { $effect(() => { runs++; return holdIcon("win:late", 36); }); });
  flushSync();
  await settle();
  await settle();
  expect(icons.get(iconKey("win:late", 36))).toBe(`blob:${KEPT + 1}`);
  expect(revoked).toEqual([]);
  expect(phone.appIcon).toHaveBeenCalledTimes(1);
  expect(runs).toBe(1);

  unmount();
  expect(revoked).toEqual([`blob:${KEPT + 1}`]);
});

it("runs a row's effect once for an icon never seen before", async () => {
  phone.appIcon.mockResolvedValue(PICTURE);
  let runs = 0;
  const unmount = $effect.root(() => { $effect(() => { runs++; return holdIcon("win:new", 36); }); });
  flushSync();
  await settle();
  expect(runs).toBe(1);
  unmount();
});
