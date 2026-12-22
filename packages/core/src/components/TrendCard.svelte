<script lang="ts">
  // The frame every Trends card shares: the heading (CardHead), the chart,
  // and one line under it saying what the chart shows. A card that follows
  // the shared Day passes `date`, and gets the date switcher and the Today
  // button beside its switches; a card that steps through something else (Before and after's
  // Markers, the hour charts' weeks) passes its own `nav` for the switcher,
  // and `today` for the Today button if it has one (Activity has only that).
  import type { Snippet } from "svelte";
  import { fitsSlot } from "../fit.svelte";
  import CardHead from "./CardHead.svelte";
  import { stepper, type DateProps } from "../stepper";
  const fit = fitsSlot();
  type Nav = { label: string; short?: string; back: boolean; forward: boolean; onback: () => void; onforward: () => void };
  type Today = { show: boolean; onclick: () => void };
  let { title, date, nav, today, tools, children, foot }: { title: string; date?: DateProps; nav?: Nav; today?: Today; tools?: Snippet; children: Snippet; foot?: Snippet } = $props();
  const step = $derived(date ? stepper(date) : null);

  // Filling a slot too short for everything (a third on a phone or a
  // Windows window), the line under the chart gives way rather than the
  // chart or table being squeezed under it. Checked whenever the slot
  // changes size or anything in the card is redrawn; the line is put back
  // and measured, then hidden again if it doesn't fit, all before the
  // screen is drawn.
  let card = $state<HTMLElement>();
  let line = $state<HTMLElement>();
  $effect(() => {
    const el = card, p = line;
    if (!fit || !el || !p) return;
    const check = () => {
      p.hidden = false;
      p.hidden = el.scrollHeight > el.clientHeight + 1;
    };
    check();
    const resized = new ResizeObserver(check);
    resized.observe(el);
    const changed = new MutationObserver(check);
    changed.observe(el, { childList: true, subtree: true, characterData: true });
    return () => { resized.disconnect(); changed.disconnect(); p.hidden = false; };
  });
</script>

<section class="card tile" class:fit bind:this={card}>
  <CardHead {title} nav={nav ?? step?.nav} today={today ?? step?.today} {tools} />
  {@render children()}
  {#if foot}<p class="foot" bind:this={line}>{@render foot()}</p>{/if}
</section>

<style>
  /* Charts draw in SVG; their text keeps the app's mono figures. */
  .card :global(svg.chart) { display: block; width: 100%; height: auto; overflow: visible; }
  /* Text inside a chart stays one size however wide the card is: each chart
     sets --k to its drawing's units per pixel (W / its width), so the
     axis size on screen is that many px times --k in the drawing. */
  .card :global(svg.chart text) { font-family: var(--mono); font-size: calc(var(--axis-size) * var(--k, 1)); fill: var(--faint); }
  /* Values and labels on a chart (text.tag) carry a halo in the card's
     colour, so they read where they cross a grid line, a column, or a
     line; the latest value at a line's end (text.end) is bold. */
  .card :global(svg.chart text.tag) { paint-order: stroke; stroke: var(--surface); stroke-width: calc(3px * var(--k, 1)); stroke-linejoin: round; }
  .card :global(svg.chart text.end) { font-weight: 700; }
  /* Filling a slot: the chart's box takes the spare height and its drawing
     is redrawn to that shape (see drawHeight). Under 64px its scale's labels
     would overlap, so the line under the card gives way first. */
  .fit :global(.plot) { flex: 1; min-height: 64px; }
  /* A line chart with labels at both ends needs more to read: .plot.tall. */
  .fit :global(.plot.tall) { min-height: 90px; }
  .fit :global(.plot svg.chart) { height: 100%; }
  .fit .foot { flex: none; }
</style>
