// The Today screen and the dashboard (Home.svelte), with every card on it, as
// a chunk of its own. The root layout draws it, but the layout also runs in
// the small windows (the tray pop-up, a blocked screen), which never show it,
// so it loads only where it's drawn. Going to Today waits for it
// (routes/+layout.ts), so Today is never drawn empty.
import type { Component } from "svelte";

class HomeView {
  /** Home.svelte, once it's here. */
  view = $state.raw<Component | null>(null);
  /** It couldn't be loaded. A WebView remembers a failed import and doesn't
   *  ask for it again, so only reloading the page does (the root layout, on Today). */
  failed = $state(false);
  #loading: Promise<void> | null = null;

  /** Loads it, once however often it's asked. Never rejects (see `failed`). */
  load = (): Promise<void> => (this.#loading ??= import("./Home.svelte").then(
    (home) => { this.view = home.default; },
    () => { this.failed = true; },
  ));
}

export const homeView = new HomeView();
