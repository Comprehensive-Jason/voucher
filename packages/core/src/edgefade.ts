/** Svelte action for a one-line sideways scroller (theme.css `.hscroll`):
 *  while more of it is out of view to the left or right, it carries
 *  `fadeleft` or `faderight`, and that edge fades out. Content that fits
 *  carries neither and shows plainly, and carries `fits`, which stops it
 *  scrolling at all: a sideways swipe on it then moves whatever holds it
 *  (the Trends pages), as it does beside it. Pass a line's text as the parameter:
 *  while any of it is out of view, hovering it with a mouse shows it
 *  whole, and new text in the same element (Svelte reuses elements in an
 *  unkeyed list) starts from its beginning and is measured again. A row of
 *  things rather than text (the tab bar's page numbers) passes nothing. */
export function edgeFade(node: HTMLElement, text?: string) {
  let last = text;
  let alive = true;
  let frame = 0;
  let titled = false;
  function measure() {
    if (!alive) return;
    const over = node.scrollWidth > node.clientWidth + 1;
    node.classList.toggle("fits", !over);
    node.classList.toggle("fadeleft", node.scrollLeft > 1);
    node.classList.toggle("faderight", node.scrollLeft + node.clientWidth < node.scrollWidth - 1);
    // Only a title it set itself, and gone once the text fits or is gone.
    if (over && last !== undefined) {
      node.title = last;
      titled = true;
    } else if (titled) {
      node.removeAttribute("title");
      titled = false;
    }
  }
  measure();
  node.addEventListener("scroll", measure, { passive: true });
  const resized = new ResizeObserver(measure);
  resized.observe(node);
  // What's inside can grow while the line keeps its width (more page numbers).
  if (node.firstElementChild) resized.observe(node.firstElementChild);
  // The font arriving widens the text without resizing its line, and so can
  // a face for new characters loading later (a line that fits doesn't scroll).
  document.fonts?.ready.then(measure);
  document.fonts?.addEventListener("loadingdone", measure);
  return {
    update(next?: string) {
      if (next !== last) {
        last = next;
        node.scrollLeft = 0;
      }
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(measure);
    },
    destroy() {
      alive = false;
      cancelAnimationFrame(frame);
      node.removeEventListener("scroll", measure);
      document.fonts?.removeEventListener("loadingdone", measure);
      resized.disconnect();
    },
  };
}
