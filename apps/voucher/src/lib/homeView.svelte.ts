// The Today screen and the dashboard (Home.svelte), with every card on it, as
// a chunk of its own. The root layout draws it, but the layout also runs in
// the small windows (the tray pop-up, a blocked screen), which never show it,
// so it loads only where it's drawn. Going to Today waits for it
// (routes/+layout.ts), so Today is never drawn empty.
import type { Component } from "svelte";

/** How many times in a row the page reloads itself for it. */
const RELOADS = 3;
/** Reloads so far without it loading, kept across them; with `set`, sets it. */
function reloads(set?: number): number {
  try {
    if (set === 0) sessionStorage.removeItem("voucher-home-reloads");
    else if (set) sessionStorage.setItem("voucher-home-reloads", String(set));
    return set ?? (Number(sessionStorage.getItem("voucher-home-reloads")) || 0);
  } catch { return RELOADS; } // nowhere to count: don't reload without end
}

class HomeView {
  /** Home.svelte, once it's here. */
  view = $state.raw<Component | null>(null);
  /** It couldn't be loaded. A WebView remembers a failed import and doesn't
   *  ask for it again, so only reloading the page does (the root layout, on Today). */
  failed = $state(false);
  /** Reloading didn't help either: Today says so, and asks before trying again. */
  gaveUp = $state(false);
  #loading: Promise<void> | null = null;

  /** Loads it, once however often it's asked. Never rejects (see `failed`). */
  load = (): Promise<void> => (this.#loading ??= import("./Home.svelte").then(
    (home) => { this.view = home.default; reloads(0); },
    () => { this.gaveUp = reloads() >= RELOADS; this.failed = true; },
  ));

  /** Reloads the page to ask for it again. Asked for by hand, it starts its count over. */
  reload = (byHand = false) => { reloads(byHand ? 0 : reloads() + 1); location.reload(); };
}

export const homeView = new HomeView();
