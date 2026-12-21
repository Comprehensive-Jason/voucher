/** Svelte action for a one-line sideways scroller (theme.css `.hscroll`):
 *  while more of it is out of view to the left or right, it carries
 *  `fadeleft` or `faderight`, and that edge fades out. Content that fits
 *  carries neither and shows plainly. Pass a line's text as the parameter:
 *  while any of it is out of view, hovering it with a mouse shows it
 *  whole, and new text in the same element (Svelte reuses elements in an
 *  unkeyed list) starts from its beginning and is measured again. A row of
 *  things rather than text (the tab bar's page numbers) passes nothing. */
export function edgeFade(node: HTMLElement, text?: string) {
  let last = text;
  let alive = true;
  let frame = 0;
  function measure() {
    if (!alive) return;
    const over = node.scrollWidth > node.clientWidth + 1;
    node.classList.toggle("fadeleft", node.scrollLeft > 1);
    node.classList.toggle("faderight", node.scrollLeft + node.clientWidth < node.scrollWidth - 1);
    if (last === undefined) return;
    if (over) node.title = last;
    else node.removeAttribute("title");
  }
  measure();
  node.addEventListener("scroll", measure, { passive: true });
  const resized = new ResizeObserver(measure);
  resized.observe(node);
  // What's inside can grow while the line keeps its width (more page numbers).
  if (node.firstElementChild) resized.observe(node.firstElementChild);
  // The font arriving widens the text without resizing its line.
  document.fonts?.ready.then(measure);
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
      resized.disconnect();
    },
  };
}
