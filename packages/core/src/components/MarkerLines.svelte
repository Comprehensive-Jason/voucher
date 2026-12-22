<script lang="ts" module>
  /** The strip above a chart's plot that holds the Markers' flags, in drawing
   *  units (`k` is units per screen pixel): pass its top as `y1`, and start the
   *  plot this far below, so no label inside the plot can cover a flag. */
  export const flagLane = (k: number) => Math.round(6 + 4 * k);
</script>

<script lang="ts">
  // Markers drawn across a chart, inside its SVG: a faint hairline at each
  // one's place with a small notched flag above the plot (the same flag as the
  // Marker button, the Log, and the keys), in the Marker colour, its text in
  // the tooltip. The same on every chart.
  //
  // They're context, so they stay quiet behind the data: Markers at the same
  // place share one line, and flags closer than a flag's width share the
  // first one's flag, so a busy week reads as a light hatch under one flag
  // rather than a solid fence.
  import MarkerFlag from "./MarkerFlag.svelte";
  let { marks, y0, y1 }: { marks: { x: number; text: string; rule: boolean }[]; y0: number; y1: number } = $props();
  /** A flag's width, plus a little air before the next. */
  const FLAG = 9;
  const lines = $derived.by(() => {
    const at = new Map<number, string[]>();
    for (const m of [...marks].sort((a, b) => a.x - b.x)) at.set(m.x, [...(at.get(m.x) ?? []), m.text]);
    return [...at].map(([x, texts]) => ({ x, text: texts.join("\n") }));
  });
  const flags = $derived.by(() => {
    const out: { x: number; last: number; texts: string[] }[] = [];
    for (const l of lines) {
      const f = out.at(-1);
      if (f && l.x - f.last < FLAG) { f.last = l.x; f.texts.push(l.text); }
      else out.push({ x: l.x, last: l.x, texts: [l.text] });
    }
    return out.map((f) => ({ x: f.x, text: f.texts.join("\n") }));
  });
</script>

<g class="markers">
  {#each lines as l}
    <line x1={l.x} x2={l.x} y1={y1} y2={y0} stroke="var(--marker)" stroke-width="1" opacity=".4"><title>{l.text}</title></line>
  {/each}
  {#each flags as f}
    <MarkerFlag x={f.x} y={y1} staff={0} title={f.text} />
  {/each}
</g>
