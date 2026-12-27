import { homeView } from "$lib/homeView.svelte";
import type { LayoutLoad } from "./$types";

// No server renders pages in Tauri (svelte.config.js).
export const ssr = false;

/** Today's screen is there before Today is shown, on a cold start and from
 *  any other page, so neither draws a frame without it. */
export const load: LayoutLoad = async ({ url }) => {
  if (url.pathname === "/") await homeView.load();
};
