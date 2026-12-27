/** Keeps rows from being drawn again for nothing. A new history usually changes
 *  only today's numbers: a row whose `text` (all it shows) reads the same keeps
 *  its object, and when every row does, so does the list. */
export function rowKeeper<R>(keyOf: (r: R) => string, text: (r: R) => string): (rows: R[]) => R[] {
  let kept = new Map<string, { text: string; row: R }>(), last: R[] = [];
  return (rows) => {
    const next = rows.map((row) => {
      const old = kept.get(keyOf(row)), now = text(row);
      return old?.text === now ? old : { text: now, row };
    });
    kept = new Map(next.map((k) => [keyOf(k.row), k]));
    const out = next.map((k) => k.row);
    return out.length === last.length && out.every((r, i) => r === last[i]) ? last : (last = out);
  };
}
