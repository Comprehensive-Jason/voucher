// A mouse wheel moves sideways strips (chart pages, Days, months) without
// Shift. Windows mice scroll only up and down; touchpads already scroll
// sideways on their own, so a mostly sideways wheel event is left alone.
//
// Where the wheel goes depends only on what's under the pointer, never on
// how far anything has scrolled, so the same spot always does the same
// thing: over a list that scrolls, the wheel scrolls that list, even once
// it reaches its end; over a strip inside a strip (a card's Days), the
// inner strip, even at its end; anywhere else (a card's heading, a chart
// that doesn't scroll, the gaps), the strip. A strip that also scrolls up
// and down (Source streaks in a short slot) marks the parts pinned beside
// its rows (the names and the runs) `data-wheel="updown"`: over those, the
// wheel scrolls it up and down instead.
import { reduced } from "./motion";

/** A burst of wheel events closer together than this is one turn. */
const TURN_GAP_MS = 150;

/** Whether `el` scrolls up and down on its own. */
function scrollsUpDown(el: Element): boolean {
  return el.scrollHeight > el.clientHeight + 1 && /auto|scroll|overlay/.test(getComputedStyle(el).overflowY);
}

/** Whether `from`, or something holding it inside `strip`, is a list that
 *  scrolls up and down: then the wheel is that list's, wherever it has
 *  scrolled to. */
function overList(from: Element | null, strip: HTMLElement): boolean {
  for (let el = from; el && el !== strip; el = el.parentElement) if (scrollsUpDown(el)) return true;
  return false;
}

/** Whether `from` is inside a part of `strip` marked to scroll it up and
 *  down, while it has rows out of view to scroll to. */
function overUpDown(from: Element | null, strip: HTMLElement): boolean {
  const part = from?.closest(`[data-wheel="updown"]`);
  return !!part && strip.contains(part) && scrollsUpDown(strip);
}

/** Whether the page around `strip` can still scroll up or down by `dy` (a
 *  screen too short for it): then the page goes first. */
function pageScrolls(strip: HTMLElement, dy: number): boolean {
  for (let el = strip.parentElement; el; el = el.parentElement) {
    if (el.scrollHeight <= el.clientHeight + 1) continue;
    if (el !== document.scrollingElement && !/auto|scroll|overlay/.test(getComputedStyle(el).overflowY)) continue;
    if (dy < 0 ? el.scrollTop > 0 : el.scrollTop + el.clientHeight < el.scrollHeight - 1) return true;
  }
  return false;
}

/** The wheel's travel in px, from whichever unit the event counts in. */
function travel(e: WheelEvent, page: number): number {
  return e.deltaMode === WheelEvent.DOM_DELTA_LINE ? e.deltaY * 40 : e.deltaMode === WheelEvent.DOM_DELTA_PAGE ? e.deltaY * page : e.deltaY;
}

/** A wheel event this module leaves alone: a strip inside took it already,
 *  Ctrl zooms, Shift is the browser's own sideways scroll, and a mostly
 *  sideways one is a touchpad's. */
function notOurs(e: WheelEvent): boolean {
  return e.defaultPrevented || e.ctrlKey || e.shiftKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX);
}

// ---- Turns ----
// A page turn takes the rest of the spin that made it, whatever slides
// under the pointer as the page moves, so one spin never turns a page and
// then scrolls a list on the new one.

/** When the turn under way ends, unless the spin goes on. */
let turnEnds = 0;
function swallowTurn(e: WheelEvent) {
  const now = performance.now();
  if (now > turnEnds) { window.removeEventListener("wheel", swallowTurn, { capture: true }); return; }
  if (e.ctrlKey) return;
  turnEnds = now + TURN_GAP_MS;
  e.preventDefault();
  e.stopPropagation();
}
function startTurn() {
  turnEnds = performance.now() + TURN_GAP_MS;
  window.addEventListener("wheel", swallowTurn, { capture: true, passive: false });
}

/** Svelte action for a sideways scroller. `pages`: it snaps to whole
 *  pages, so each turn of the wheel moves one page; otherwise the wheel
 *  scrolls it as far as it would scroll a page down. */
export function wheelScroll(node: HTMLElement, options: { pages?: boolean } = {}) {
  let pages = !!options.pages;
  function onWheel(e: WheelEvent) {
    if (notOurs(e) || overList(e.target as Element, node) || overUpDown(e.target as Element, node)) return;
    // A strip with nothing out of view isn't one; the wheel goes to whatever holds it.
    if (node.scrollWidth <= node.clientWidth + 1) return;
    const dy = travel(e, node.clientWidth);
    if (pageScrolls(node, dy)) return;
    // Over this strip, the wheel is this strip's, even at its end.
    e.preventDefault();
    const room = dy < 0 ? node.scrollLeft > 1 : node.scrollLeft + node.clientWidth < node.scrollWidth - 1;
    if (!room) return;
    if (!pages) {
      node.scrollBy({ left: dy });
      return;
    }
    startTurn();
    node.scrollBy({ left: Math.sign(dy) * node.clientWidth, behavior: reduced() ? "auto" : "smooth" });
  }
  node.addEventListener("wheel", onWheel, { passive: false });
  return {
    update(next: { pages?: boolean } = {}) { pages = !!next.pages; },
    destroy() { node.removeEventListener("wheel", onWheel); },
  };
}

/** Svelte action for something that turns pages without scrolling itself
 *  (a page bar): each turn of the wheel over it calls `turn` once, with 1
 *  for down (the next page) and -1 for up. */
export function wheelTurns(node: HTMLElement, turn: (way: 1 | -1) => void) {
  let current = turn;
  function onWheel(e: WheelEvent) {
    if (notOurs(e)) return;
    e.preventDefault();
    startTurn();
    current(e.deltaY > 0 ? 1 : -1);
  }
  node.addEventListener("wheel", onWheel, { passive: false });
  return {
    update(next: (way: 1 | -1) => void) { current = next; },
    destroy() { node.removeEventListener("wheel", onWheel); },
  };
}
