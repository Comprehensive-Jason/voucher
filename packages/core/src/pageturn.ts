// Turning the page in view from the keyboard (Left and Right): whichever
// strip of pages is on screen (the dashboard's, the phone's Trends) says how
// to turn it, and the app's shortcuts call `turnPage`.

type Turn = (way: 1 | -1) => void;
let turner: Turn | null = null;

/** Makes `turn` the page turner; returns the function that stops it being one. */
export function pageTurner(turn: Turn): () => void {
  turner = turn;
  return () => { if (turner === turn) turner = null; };
}

/** Turns the page in view: 1 for the next, -1 for the one before. False when no strip of pages is on screen. */
export function turnPage(way: 1 | -1): boolean {
  if (!turner) return false;
  turner(way);
  return true;
}

/** A strip of pages carries `data-page-strip`, so Left and Right inside it
 *  turn its pages rather than being left to it as a scroller of its own. */
export const PAGE_STRIP = "[data-page-strip]";
