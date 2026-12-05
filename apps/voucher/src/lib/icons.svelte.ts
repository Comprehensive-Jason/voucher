// App icons from the device, fetched once each (a few at a time) and shared
// by every list that shows them. Null means the device has no icon for it.
import { appIcon, onWindows } from "$lib/device";

export const icons = $state<Record<string, string | null>>({});

const asked = new Set<string>();
const waiting: string[] = [];
let running = 0;

/** Starts fetching an app's icon, unless it has been asked for already. */
export function wantIcon(pkg: string) {
  if (asked.has(pkg)) return;
  asked.add(pkg);
  // Windows reads its programs' icons; Android has its apps'. Neither has
  // one for the other's, or for members like "Every game".
  if (onWindows ? !pkg.startsWith("win:") : pkg.includes(":")) { icons[pkg] = null; return; }
  waiting.push(pkg);
  pump();
}

function pump() {
  while (running < 4 && waiting.length) {
    const pkg = waiting.shift()!;
    running++;
    appIcon(pkg).then((src) => { icons[pkg] = src; }).finally(() => { running--; pump(); });
  }
}
