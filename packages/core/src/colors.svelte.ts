// Names and colours of the sources, kept by the Ledger so every device draws a
// source the same way. Anything that draws a source reads them through
// sources.ts, so a rename or a new colour shows everywhere at once.
// Kinds too, so a source is judged by what it counts rather than by its id.
export const custom = $state<{ sources: Record<string, string>; names: Record<string, string>; kinds: Record<string, string> }>({ sources: {}, names: {}, kinds: {} });

import { untrack } from "svelte";
import { current } from "./palette";

type Named = { name?: string | null; color?: string | null; kind?: string | null };

/** Takes names and chosen colours from the Ledger's settings (a map by id),
 *  Today's sources (a list with ids), or the desktop's colour map. */
export function rememberSources(sources: Record<string, Named | string> | (Named & { id: string })[]) {
  const entries: [string, Named | string][] = Array.isArray(sources) ? sources.map((s) => [s.id, s]) : Object.entries(sources);
  const colors: Record<string, string> = {};
  // Callers run inside effects: reading what this writes would make them
  // rerun forever, so the old names are read untracked.
  const names: Record<string, string> = untrack(() => ({ ...custom.names }));
  const kinds: Record<string, string> = untrack(() => ({ ...custom.kinds }));
  for (const [id, v] of entries) {
    const color = typeof v === "string" ? v : v?.color;
    // A swatch that moved in a retheme shows as the one it became.
    if (color) colors[id] = current(color);
    if (typeof v !== "string" && v?.name) names[id] = v.name;
    if (typeof v !== "string" && v?.kind) kinds[id] = v.kind;
  }
  // Only a real change is written, so nothing redraws for nothing.
  const same = (a: Record<string, string>, b: Record<string, string>) => JSON.stringify(a) === JSON.stringify(b);
  untrack(() => {
    if (!same(custom.sources, colors)) custom.sources = colors;
    if (!same(custom.names, names)) custom.names = names;
    if (!same(custom.kinds, kinds)) custom.kinds = kinds;
  });
}
