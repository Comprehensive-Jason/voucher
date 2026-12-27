// Holding a card's heading to arrange the cards, on the dashboard and in the
// phone's list.

/** How long a press is held before it becomes a drag, in ms. */
export const HOLD_MS = 450;

/** The release that ends a hold isn't also a tap on what's under it. */
export function swallowClick() {
  const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); };
  window.addEventListener("click", stop, { capture: true, once: true });
  setTimeout(() => window.removeEventListener("click", stop, { capture: true }), 600);
}
