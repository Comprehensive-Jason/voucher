<svelte:options namespace="svg" />

<script lang="ts">
  // A Marker's flag, inside an SVG: a notched pennant on a staff, the same
  // flag as the Marker button, in every chart and key that plants one. In the
  // SVG's own units, (x, y) is the top of the staff, where the pennant hangs;
  // `size` scales the whole flag (at 1 the pennant is 7 wide); `staff` is the
  // staff's length, 0 for the pennant alone over a chart's own hairline.
  let { x = 0, y = 0, size = 1, staff = 10.2, color = "var(--marker)", title }: {
    x?: number; y?: number; size?: number; staff?: number; color?: string; title?: string;
  } = $props();
</script>

<g transform="translate({x} {y}) scale({size})">
  {#if title}<title>{title}</title>{/if}
  {#if staff}<path d="M0 {staff}V0" stroke={color} stroke-width="1.6" stroke-linecap="round" />{/if}
  <path d="M0 0h7l-2 2.75 2 2.75h-7z" fill={color} />
</g>
