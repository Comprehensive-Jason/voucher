// The icon cache's rules: what is fetched, how big, and which blob URLs are
// let go. The device is a stub, and time only moves when a test moves it.
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const phone = vi.hoisted(() => ({ onWindows: false, appIcon: vi.fn<(pkg: string, size?: number) => Promise<string | null>>() }));
vi.mock("$lib/device", () => phone);

const PICTURE = "data:image/png;base64,AQID";
let made: Blob[], revoked: string[];

/** A fresh cache on a screen of this density. */
async function cache({ density = 2, windows = false } = {}) {
  vi.resetModules();
  phone.onWindows = windows;
  vi.stubGlobal("devicePixelRatio", density);
  return import("./icons.svelte");
}
const settle = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.useFakeTimers();
  made = []; revoked = [];
  phone.appIcon.mockReset().mockResolvedValue(PICTURE);
  vi.spyOn(URL, "createObjectURL").mockImplementation((b) => `blob:${made.push(b as Blob)}`);
  vi.spyOn(URL, "revokeObjectURL").mockImplementation((url) => void revoked.push(url));
});
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); vi.restoreAllMocks(); });

it("turns the device's data URL into a blob URL holding the same picture", async () => {
  const { holdIcon, iconKey, iconReady, icons } = await cache();
  holdIcon("com.a", 36);
  expect(icons.get(iconKey("com.a", 36))).toBeNull();
  await settle();
  expect(icons.get(iconKey("com.a", 36))).toBe("blob:1");
  expect(iconReady("com.a", 36)).toBe(true);
  expect(made[0].type).toBe("image/png");
  expect([...new Uint8Array(await made[0].arrayBuffer())]).toEqual([1, 2, 3]);
});

it("asks for as many pixels as the screen draws, once for every list", async () => {
  const { holdIcon } = await cache({ density: 3.6 });
  holdIcon("com.a", 30);
  holdIcon("com.a", 36);
  holdIcon("com.a", 76);
  await settle();
  expect(phone.appIcon.mock.calls).toEqual([["com.a", 130], ["com.a", 274]]);
});

it("drops the longest unused icons over the limit, and fetches one again when it's needed", async () => {
  const { holdIcon, iconKey, icons, KEPT } = await cache();
  for (let i = 0; i < KEPT + 2; i++) {
    const release = holdIcon(`com.${i}`, 36);
    await settle();
    release();
    // Used again, so the first app outlasts the second and third.
    if (i === 2) holdIcon("com.0", 36)();
  }
  expect(revoked).toEqual(["blob:2", "blob:3"]);
  expect(icons.has(iconKey("com.1", 36))).toBe(false);
  expect(icons.get(iconKey("com.0", 36))).toBe("blob:1");
  phone.appIcon.mockClear();
  holdIcon("com.0", 36);
  holdIcon("com.1", 36);
  await settle();
  expect(phone.appIcon.mock.calls).toEqual([["com.1", 72]]);
});

it("never drops an icon a row still shows, until the last such row is gone", async () => {
  const { holdIcon, KEPT } = await cache();
  const second = holdIcon("com.0", 36);
  const releases = Array.from({ length: KEPT + 5 }, (_, i) => holdIcon(`com.${i}`, 36));
  await settle();
  expect(revoked).toEqual([]);
  // Twice is the same as once: the other row still holds it.
  releases[0](); releases[0]();
  expect(revoked).toEqual([]);
  second();
  expect(revoked).toEqual(["blob:1"]);
  for (const release of releases) release();
  expect(revoked).toHaveLength(5);
});

it("skips icons whose rows went before their turn", async () => {
  const { holdIcon } = await cache();
  const releases = Array.from({ length: 10 }, (_, i) => holdIcon(`com.${i}`, 36));
  for (const release of releases) release();
  await settle();
  expect(phone.appIcon).toHaveBeenCalledTimes(4);
  holdIcon("com.9", 36);
  await settle();
  expect(phone.appIcon).toHaveBeenLastCalledWith("com.9", 72);
});

it("on Windows, asks again for a missing icon after five seconds", async () => {
  const { holdIcon, icons } = await cache({ windows: true });
  phone.appIcon.mockResolvedValue(null);
  holdIcon("win:notes.exe", 36)();
  holdIcon("win:notes.exe", 36);
  await settle();
  await vi.advanceTimersByTimeAsync(4900);
  holdIcon("win:notes.exe", 36);
  expect(phone.appIcon).toHaveBeenCalledTimes(1);
  phone.appIcon.mockResolvedValue(PICTURE);
  await vi.advanceTimersByTimeAsync(200);
  holdIcon("win:notes.exe", 30);
  await settle();
  expect(phone.appIcon).toHaveBeenCalledTimes(2);
  expect(icons.get("win:notes.exe")).toBe("blob:1");
});

it("on Android, asks once for an app without an icon, and never for another system's", async () => {
  const { holdIcon } = await cache();
  phone.appIcon.mockResolvedValue(null);
  holdIcon("com.gone", 36);
  holdIcon("win:notes.exe", 36);
  await settle();
  await vi.advanceTimersByTimeAsync(60_000);
  holdIcon("com.gone", 36);
  await settle();
  expect(phone.appIcon.mock.calls).toEqual([["com.gone", 72]]);
});
