// How far a list has scrolled and how much of it is in view, kept up to date
// for a card that draws only the part in view (drawn.ts).

/** Put `follow` on the scroller (`use:view.follow`); read `at`, its scroll
 *  offset, and `size`, its height or width in view, in px. Call `sync` after
 *  scrolling it with no animation: the browser reports that a frame late, which
 *  would show one frame of the new place with the old place's part drawn. */
export function scrollView(axis: "x" | "y") {
  let at = $state(0), size = $state(0);
  let scroller: HTMLElement | undefined;
  function measure() {
    if (!scroller) return;
    at = axis === "x" ? scroller.scrollLeft : scroller.scrollTop;
    size = axis === "x" ? scroller.clientWidth : scroller.clientHeight;
  }
  function follow(node: HTMLElement) {
    scroller = node;
    measure();
    node.addEventListener("scroll", measure, { passive: true });
    const resized = new ResizeObserver(measure);
    resized.observe(node);
    return { destroy() { node.removeEventListener("scroll", measure); resized.disconnect(); scroller = undefined; } };
  }
  return { get at() { return at; }, get size() { return size; }, follow, sync: measure };
}
