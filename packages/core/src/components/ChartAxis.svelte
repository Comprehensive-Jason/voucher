<script lang="ts">
  // A chart's number axis, drawn inside its SVG: dashed lines across at each
  // tick, the numbers at the left, and the axis's name turned up the side.
  // The same on every line chart. Leave room for it: x0 of about 40.
  // A `goal` puts the Daily goal's number among them in gold, level with the
  // line the chart draws for it: out of the plot, where a label would cover
  // the data or a Marker. A tick too close to it gives way (`k` is the
  // chart's drawing units per screen pixel).
  let { ticks, yAt, x0, x1, y0, y1, title, goal = 0, k = 1, format = (v: number) => String(v) }: {
    ticks: number[]; yAt: (v: number) => number; x0: number; x1: number; y0: number; y1: number; title: string; goal?: number; k?: number; format?: (v: number) => string;
  } = $props();
  const clear = (t: number) => !goal || Math.abs(yAt(t) - yAt(goal)) >= 10 * k;
  const mid = $derived((y0 + y1) / 2);
</script>

<g class="axis">
  {#each ticks as t}
    {#if !t || clear(t)}<line x1={x0} x2={x1} y1={yAt(t)} y2={yAt(t)} stroke="var(--line)" stroke-dasharray={t ? "3 4" : ""} />{/if}
    {#if clear(t)}<text x={x0 - 6} y={yAt(t) + 3.5} text-anchor="end">{format(t)}</text>{/if}
  {/each}
  {#if goal}<text class="goal" x={x0 - 6} y={yAt(goal) + 3.5} text-anchor="end" style="fill: var(--goal)"><title>Daily goal</title>{format(goal)}</text>{/if}
  <text class="title" x="10" y={mid} text-anchor="middle" transform="rotate(-90 10 {mid})">{title}</text>
</g>

<style>
  /* The axis's name is quieter than its numbers: smaller and dimmer, so it labels without cluttering. */
  .title { font-size: calc(9px * var(--k, 1)); fill: var(--faint); letter-spacing: .04em; }
  .goal { font-weight: 700; }
</style>
