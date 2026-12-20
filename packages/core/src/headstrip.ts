// On the phone each card's heading (CardHead) sits beside the card's name,
// in the strip to the right of its folder tab, so it takes no row from the
// card. The phone's page turns this on for everything inside it and gives
// each slot a strip, marked `data-strip`.
import { getContext, setContext } from "svelte";

const KEY = Symbol("headstrip");
/** Call from the page whose slots have strips. */
export const headsInStrips = () => setContext(KEY, true);
/** Whether this card's heading goes in its slot's strip. */
export const inStrip = (): boolean => getContext<boolean>(KEY) ?? false;

/** Moves a heading out of its card and into its slot's strip. The card clips what's past its edges, so it can't just be drawn up there. */
export function toStrip(node: HTMLElement) {
  node.closest("[data-slot]")?.querySelector("[data-strip]")?.append(node);
}
