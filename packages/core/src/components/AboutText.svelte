<script lang="ts">
  // A line of a card's explanation (lib/about.ts), with its {hue:words}
  // markup shown in ink on a wash of the color, with a solid underline in it.
  // Other text in the same look (an Insight's sentence, naming a source or
  // blocklist) passes its runs as `parts`, where a run can carry a color of
  // its own instead of a hue.
  import { HUES, runs, type Run } from "../about";
  let { text = "", parts: given }: { text?: string; parts?: Run[] } = $props();
  const parts = $derived(given ?? runs(text));
</script>

{#each parts as r, i (i)}{#if r.hue}<span class="hue" class:multi={r.hue === "sources"} style="--hue: {HUES[r.hue]}">{r.text}</span>{:else if r.color}<span class="hue" style="--hue: {r.color}">{r.text}</span>{:else}{r.text}{/if}{/each}

<style>
  .hue { font-weight: 500; color: var(--ink); background: color-mix(in oklab, var(--hue) 22%, var(--surface)); box-shadow: inset 0 -2px 0 var(--hue); border-radius: 3px 3px 0 0; padding: 0 2px; margin: 0 -2px; -webkit-box-decoration-break: clone; box-decoration-break: clone; }
  /* Several colors (a source's own): a band of source colors under the words. */
  .multi { background: var(--hue) no-repeat left bottom / 100% 2px, var(--hatch); box-shadow: none; padding-bottom: 1px; }
</style>
