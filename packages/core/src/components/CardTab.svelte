<script lang="ts">
  // A card's name on a folder tab: the card's left edge carries straight on
  // up into the tab, rounds over its top, and the tab's right side ramps
  // smoothly back down into the card's top edge, as on a paper folder. Drawn
  // as one outline; the tab's fill covers the card's border under it, so
  // card and tab read as one shape. It stands on the card's top border line,
  // flush with the card's left side (whose top-left
  // corner is square, so the edge runs on without a break). A card with two
  // tabs draws the one not in use `behind`: the card's top edge runs on in
  // front of it, and its fill is the page's. A tab `along` the edge,
  // past the card's corner, has the same upright left side, and the edge
  // curves up into it. The phone's tabs are `tall`, to match the controls in
  // the strip beside them (headstrip.ts), and closer around their names.
  let { name, tall = false, behind = false, along = false }: { name: string; tall?: boolean; behind?: boolean; along?: boolean } = $props();
  /** The tab's top-left corner, the width of the ramp down on its right, the name's inset (the card's own padding, so it lines up with what's below), and the curve up into a tab `along` the edge. */
  const R = 10, RAMP = 22, PAD = 18, FOOT = 7;
  const rise = $derived(tall ? 30 : 20);
  /** The room after the name, and before it in a tab `along` the edge. */
  const end = $derived(tall ? 12 : PAD);
  const start = $derived(along ? end : PAD);
  let textWidth = $state(0);
  /** Where the upright left side stands. */
  const x = $derived(along ? FOOT : 0);
  const w = $derived(x + start + Math.ceil(textWidth) + end + RAMP);
  // Border lines' centres sit half a pixel in from the edges.
  const y = $derived(rise + 0.5);
  /** Up the left side (from a curve out of the edge, for a tab along it), over the rounded corner, along the top, and down the ramp into the card's top edge. */
  const foot = $derived(along ? `M0,${y} H0.5 A${FOOT},${FOOT} 0 0 0 ${x + 0.5},${y - FOOT}` : `M0.5,${rise + 1}`);
  const outline = $derived(`${foot} L${x + 0.5},${R + 0.5} A${R},${R} 0 0 1 ${x + R + 0.5},0.5 L${w - RAMP},0.5 C${w - RAMP * 0.45},0.5 ${w - RAMP * 0.55},${y} ${w},${y}`);
</script>

<span class="cardtab" style="width: {w}px; height: {rise + 1}px">
  <svg width={w} height={rise + 1} viewBox="0 0 {w} {rise + 1}" aria-hidden="true">
    <!-- The fill reaches a pixel below the border line, covering it under the tab. -->
    <path d="{outline} L{w},{rise + (behind ? 0 : 1)} L0,{rise + (behind ? 0 : 1)} Z" fill={behind ? "var(--ground)" : "var(--surface)"} />
    <path d={outline} fill="none" stroke="var(--line)" stroke-width="1" />
  </svg>
  <span class="cap name" bind:clientWidth={textWidth} style="left: {x + start}px; height: {rise + 1}px">{name}</span>
</span>

<style>
  .cardtab { position: relative; display: block; }
  svg { position: absolute; inset: 0; display: block; overflow: visible; }
  .name { position: absolute; top: 1px; display: flex; align-items: center; font-size: 10px; line-height: 1; white-space: nowrap; }
</style>
