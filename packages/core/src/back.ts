// Android's Back (the edge gesture or the button) while something is open over
// the page: it closes that, not the page under it. Tauri hands Back to the web
// page only while the page listens, so this listens only while something is
// open. The rest of the time Back stays Android's own: to the page before, or
// out of the app from the first one.
import { onBackButtonPress } from "@tauri-apps/api/app";
import { inTauri } from "./api";

interface Layer {
  /** False once it has started to close. */
  open: () => boolean;
  close: () => void;
}
/** What is open over the page, the latest last. */
const layers: Layer[] = [];
let stop: (() => void) | null = null;

function listen(): () => void {
  const listening = onBackButtonPress(({ canGoBack }) => {
    const top = layers.findLast((l) => l.open());
    if (top) top.close();
    // The last one is still sliding away: this Back is for the page.
    else if (canGoBack) history.back();
  });
  listening.catch(() => {});
  return () => { listening.then((l) => l.unregister()).catch(() => {}); };
}

/** Back closes this layer while it's the one on top; returns a function that ends that. */
export function closeOnBack(layer: Layer): () => void {
  if (!inTauri || !/Android/.test(navigator.userAgent)) return () => {};
  layers.push(layer);
  stop ??= listen();
  return () => {
    layers.splice(layers.indexOf(layer), 1);
    if (!layers.length) { stop?.(); stop = null; }
  };
}
