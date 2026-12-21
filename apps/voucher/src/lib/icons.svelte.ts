// App icons from the device, shared by every list. Windows may only find
// a program once it starts, so a later list can retry a missing icon.
import { appIcon, onWindows } from "$lib/device";

export const icons = $state<Record<string, string | null>>({});

// Infinity while queued, in flight, or settled. Keep this outside Svelte
// state so getting an answer doesn't trigger another request.
const retryAt = new Map<string, number>();
const waiting: string[] = [];
let running = 0;

/** Starts fetching an app's icon when a list needs it. */
export function wantIcon(pkg: string) {
  if (performance.now() < (retryAt.get(pkg) ?? 0)) return;
  retryAt.set(pkg, Infinity);
  // Windows reads its programs' icons; Android has its apps'. Neither has
  // one for the other's, or for game entries.
  if (onWindows ? !/^(win|pwa):/.test(pkg) : pkg.includes(":")) { icons[pkg] = null; return; }
  waiting.push(pkg);
  pump();
}

function pump() {
  while (running < 4 && waiting.length) {
    const pkg = waiting.shift()!;
    running++;
    appIcon(pkg).then((src) => {
      icons[pkg] = src;
      if (onWindows && src === null) retryAt.set(pkg, performance.now() + 5000);
    }).finally(() => { running--; pump(); });
  }
}
