// Compares two Ledger answers without turning either into text: the history
// is about half a megabyte as text, and screens ask for it every minute.

/** The keys of the objects being compared, innermost last, up to `top`. One
 *  list, used again each time, so a comparison leaves no garbage behind. */
const keys: string[] = [];
let top = 0;

/** Whether two Ledger answers say the same thing, so a screen can keep what
 *  it shows (and skip a redraw) when a fresh answer hasn't changed. The order
 *  of keys counts, as it does in text, since some lists are drawn in it.
 *  Anything that isn't plain data counts as changed: a needless redraw is
 *  fine, and a stale screen isn't. An object is always the same as itself, so
 *  an answer someone holds must never be changed in place. */
export function sameAnswer(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || !a || !b) return a !== a && b !== b; // NaN, which never equals itself
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (!sameAnswer(a[i], b[i])) return false;
    return true;
  }
  if (Object.getPrototypeOf(a) !== Object.prototype || Object.getPrototypeOf(b) !== Object.prototype) return false;
  const from = top;
  for (const key in b) keys[top++] = key;
  const end = top;
  let at = from, same = true;
  for (const key in a) {
    if (at === end || keys[at++] !== key || !sameAnswer((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key])) { same = false; break; }
  }
  top = from;
  return same && at === end;
}
