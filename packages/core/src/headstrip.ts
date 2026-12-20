// Each card's heading (CardHead) sits beside the card's name, in the strip
// to the right of its folder tab, so it takes no row from the card. A slot
// (marked `data-slot`) starts with a CardTop, whose strip is marked
// `data-strip`.

/** The strip of the slot holding `node`, if it has one. */
export const stripOf = (node: Element) => node.closest("[data-slot]")?.querySelector("[data-strip]") ?? null;

/** Moves a heading out of its card and into its slot's strip. The card clips
 *  what's past its edges, so it can't just be drawn up there. Outside the
 *  card, it has to be taken away itself when the card goes. */
export function toStrip(node: HTMLElement) {
  stripOf(node)?.append(node);
  return { destroy: () => node.remove() };
}
