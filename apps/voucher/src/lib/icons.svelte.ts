// App icons from the device, shared by every list. A list holds each icon it
// shows; one nobody holds is kept for the next list until newer ones push it
// out. Windows may only find a program once it starts, so a later list can
// retry a missing icon.
import { untrack } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { appIcon, onWindows } from "$lib/device";

/** Icons kept, counting those on screen. Held icons are never dropped, so a
 *  longer list can go over until it closes. */
export const KEPT = 80;
/** The largest icon a list draws, in CSS pixels. Smaller ones share its picture. */
const LIST_SIZE = 36;

/** Each icon by its key: a blob URL, or null while it has none. */
export const icons = new SvelteMap<string, string | null>();

// All of these stay outside Svelte state, so getting an answer doesn't
// trigger another request.
/** Infinity while queued, in flight, or settled. */
const retryAt = new Map<string, number>();
/** How many mounted lists' rows show each icon. */
const holds = new Map<string, number>();
/** Every live blob URL, the longest unused first. */
const urls = new Map<string, string>();
type Wanted = { key: string; pkg: string; pixels: number };
const waiting: Wanted[] = [];
let running = 0;

/** The screen's own pixels, so an icon is as sharp as the device can draw it. */
const pixelsFor = (size: number) => Math.ceil(Math.max(size, LIST_SIZE) * (globalThis.devicePixelRatio || 1));

/** Where an icon is kept. Windows sends one size for all. */
export const iconKey = (pkg: string, size: number) => (onWindows ? pkg : `${pkg}@${pixelsFor(size)}`);

/** Whether an icon can be drawn at once. Not reactive. */
export const iconReady = (pkg: string, size: number) => urls.has(iconKey(pkg, size));

/** Fetches an app's icon if needed, and keeps it until the returned function is called.
 *  Untracked, so an effect that holds an icon doesn't run again when it arrives:
 *  letting go for that moment could drop the icon it is showing. */
export function holdIcon(pkg: string, size: number): () => void {
  const key = iconKey(pkg, size);
  holds.set(key, (holds.get(key) ?? 0) + 1);
  untrack(() => want({ key, pkg, pixels: pixelsFor(size) }));
  let held = true;
  return () => {
    if (!held) return;
    held = false;
    const left = holds.get(key)! - 1;
    if (left) { holds.set(key, left); return; }
    holds.delete(key);
    // Used until now, so it's the last to go.
    const url = urls.get(key);
    if (url) { urls.delete(key); urls.set(key, url); }
    trim();
  };
}

function want(icon: Wanted) {
  if (performance.now() < (retryAt.get(icon.key) ?? 0)) return;
  retryAt.set(icon.key, Infinity);
  // An entry of its own from the start, so a row waits on its icon alone.
  if (!icons.has(icon.key)) icons.set(icon.key, null);
  // Windows reads its programs' icons; Android has its apps'. Neither has
  // one for the other's, or for game entries.
  if (onWindows ? !/^(win|pwa):/.test(icon.pkg) : icon.pkg.includes(":")) return;
  waiting.push(icon);
  pump();
}

function pump() {
  while (running < 4 && waiting.length) {
    const { key, pkg, pixels } = waiting.shift()!;
    // Its list closed, or the search dropped its row, before its turn came.
    if (!holds.has(key)) { retryAt.delete(key); continue; }
    running++;
    appIcon(pkg, pixels).then((src) => {
      if (src === null) {
        if (onWindows) retryAt.set(key, performance.now() + 5000);
        return;
      }
      const url = blobUrl(src);
      urls.set(key, url);
      icons.set(key, url);
      trim();
    }).finally(() => { running--; pump(); });
  }
}

/** Drops the longest unused icons over the limit, skipping any on screen. */
function trim() {
  for (const [key, url] of urls) {
    if (urls.size <= KEPT) return;
    if (holds.has(key)) continue;
    urls.delete(key);
    icons.delete(key);
    retryAt.delete(key);
    URL.revokeObjectURL(url);
  }
}

/** The picture in a base64 data URL as a blob URL, so its bytes leave the script's memory. */
function blobUrl(data: string): string {
  const comma = data.indexOf(",");
  const bytes = Uint8Array.from(atob(data.slice(comma + 1)), (c) => c.charCodeAt(0));
  return URL.createObjectURL(new Blob([bytes], { type: data.slice("data:".length, data.indexOf(";")) }));
}
