// How far a list has scrolled and how much of it is in view, kept up to date
// for a card that draws only the part in view (drawn.ts).

/** Put `follow` on the scroller (`use:view.follow`); read `at`, its scroll
 *  offset, and `size`, its height or width in view, in px. */
export function scrollView(axis: "x" | "y") {
  let at = $state(0), size = $state(0);
  function follow(node: HTMLElement) {
    const measure = () => {
      at = axis === "x" ? node.scrollLeft : node.scrollTop;
      size = axis === "x" ? node.clientWidth : node.clientHeight;
    };
    measure();
    node.addEventListener("scroll", measure, { passive: true });
    const resized = new ResizeObserver(measure);
    resized.observe(node);
    return { destroy() { node.removeEventListener("scroll", measure); resized.disconnect(); } };
  }
  return { get at() { return at; }, get size() { return size; }, follow };
}
