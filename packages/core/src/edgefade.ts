/** Svelte action for a one-line sideways scroller (theme.css `.hscroll`):
 *  while more of it is out of view to the left or right, it carries
 *  `fadeleft` or `faderight`, and that edge fades out. Text that fits
 *  carries neither and shows plainly. Pass the text as the parameter, so
 *  new text in the same element (Svelte reuses it) is measured again. */
export function edgeFade(node: HTMLElement, _text?: unknown) {
  function measure() {
    node.classList.toggle("fadeleft", node.scrollLeft > 1);
    node.classList.toggle("faderight", node.scrollLeft + node.clientWidth < node.scrollWidth - 1);
  }
  measure();
  node.addEventListener("scroll", measure, { passive: true });
  const resized = new ResizeObserver(measure);
  resized.observe(node);
  // The font arriving widens the text without resizing its line.
  document.fonts?.ready.then(measure);
  return {
    update() { requestAnimationFrame(measure); },
    destroy() {
      node.removeEventListener("scroll", measure);
      resized.disconnect();
    },
  };
}
