// A mouse wheel moves sideways strips (chart pages, Days, months) without
// Shift. Windows mice scroll only up and down; touchpads already scroll
// sideways on their own, so a mostly sideways wheel event is left alone.
import { reduced } from "./motion";

/** A burst of wheel events closer together than this is one turn. */
const TURN_GAP_MS = 150;

/** Whether `from`, or something holding it, can still scroll up or down by
 *  `dy`: then the wheel is for that, not for the strip. */
function scrollsVertically(from: Element | null, dy: number): boolean {
  for (let el = from; el; el = el.parentElement) {
    if (el.scrollHeight <= el.clientHeight + 1) continue;
    if (el !== document.scrollingElement && !/auto|scroll|overlay/.test(getComputedStyle(el).overflowY)) continue;
    if (dy < 0 ? el.scrollTop > 0 : el.scrollTop + el.clientHeight < el.scrollHeight - 1) return true;
  }
  return false;
}

/** Svelte action for a sideways scroller. `pages`: it snaps to whole
 *  pages, so each turn of the wheel moves one page; otherwise the wheel
 *  scrolls it as far as it would scroll a page down. */
export function wheelScroll(node: HTMLElement, options: { pages?: boolean } = {}) {
  let pages = !!options.pages;
  let turnEnds = 0;
  function onWheel(e: WheelEvent) {
    // A strip inside this one took it already; Ctrl zooms; Shift is the browser's own sideways scroll.
    if (e.defaultPrevented || e.ctrlKey || e.shiftKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    const dy = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? e.deltaY * 40 : e.deltaMode === WheelEvent.DOM_DELTA_PAGE ? e.deltaY * node.clientWidth : e.deltaY;
    const room = dy < 0 ? node.scrollLeft > 1 : node.scrollLeft + node.clientWidth < node.scrollWidth - 1;
    if (!room || scrollsVertically(e.target as Element, dy)) return;
    e.preventDefault();
    if (!pages) {
      node.scrollBy({ left: dy });
      return;
    }
    const now = performance.now(), newTurn = now > turnEnds;
    turnEnds = now + TURN_GAP_MS;
    if (newTurn) node.scrollBy({ left: Math.sign(dy) * node.clientWidth, behavior: reduced() ? "auto" : "smooth" });
  }
  node.addEventListener("wheel", onWheel, { passive: false });
  return {
    update(next: { pages?: boolean } = {}) { pages = !!next.pages; },
    destroy() { node.removeEventListener("wheel", onWheel); },
  };
}
