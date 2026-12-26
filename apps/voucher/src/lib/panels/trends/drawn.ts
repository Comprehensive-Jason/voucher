// Which rows (or columns) of a long, evenly spaced list to draw: the ones in
// view and some spare either side, so a card with a year of Days keeps only
// what can be seen in the page. All the positions are the list's own, 0 for
// its first item, so whatever isn't drawn keeps its room.

/** The first item to draw: `over` spare ones before the first in view,
 *  rounded down to a multiple of `step`, so a scroll redraws only every few
 *  items. Never so far on that nothing is left, whatever `from` says (a
 *  scroll position from before the list got shorter). */
export function firstDrawn(from: number, pitch: number, count: number, over: number, step = 4): number {
  const first = Math.floor((Math.floor(from / pitch) - over) / step) * step;
  return Math.max(0, Math.min(first, count - over));
}

/** One past the last item to draw, for a view ending at `to`: `over` spare
 *  ones after the last in view, rounded up to a multiple of `step`. */
export function endDrawn(to: number, pitch: number, count: number, over: number, step = 4): number {
  const end = Math.ceil((Math.ceil(to / pitch) + over) / step) * step;
  return Math.max(0, Math.min(Math.max(end, over), count));
}

/** The items to draw, in order: `first` up to `end`, and, for items the
 *  keyboard moves through, the list's own first and last and the focused one
 *  with its neighbors. Those are always there, so Tab goes from one item to
 *  the next (and in and out of the list at its ends) as if all were drawn,
 *  and focus stays put when the list scrolls away from it. */
export function drawnWithFocus(first: number, end: number, count: number, focused: number): number[] {
  const out = new Set<number>([0, count - 1]);
  for (let i = first; i < end; i++) out.add(i);
  if (focused >= 0) for (const i of [focused - 1, focused, focused + 1]) out.add(i);
  return [...out].filter((i) => i >= 0 && i < count).sort((a, b) => a - b);
}
