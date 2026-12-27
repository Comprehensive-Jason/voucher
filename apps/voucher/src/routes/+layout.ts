import { homeView } from "$lib/homeView.svelte";
import type { LayoutLoad } from "./$types";

// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
export const ssr = false;

/** Today's screen is there before Today is shown, on a cold start and from
 *  any other page, so neither draws a frame without it. */
export const load: LayoutLoad = async ({ url }) => {
  if (url.pathname === "/") await homeView.load();
};
