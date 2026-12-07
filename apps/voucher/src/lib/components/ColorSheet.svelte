<script lang="ts">
  // Picks the color a source or blocklist is drawn in: the palette's rows,
  // light to dark, each running around the color wheel. A color saved before
  // salmon meant Unlock, or near gold (the Daily goal), still shows as the
  // current one, but is no longer offered.
  import Sheet from "$core/components/Sheet.svelte";
  import { PALETTE, current as latest, nearGoal, nearSpend } from "$core/palette";

  let { title, current, fallback = null, onpick, onclose }: {
    title: string;
    current: string;
    /** The default color, offered as "Default color" when a choice can be undone. */
    fallback?: string | null;
    onpick: (color: string | null) => void;
    onclose: () => void;
  } = $props();
  // A saved swatch that moved in a retheme shows as, and checks, the one it became.
  const now = $derived(latest(current).toLowerCase());
  const retired = $derived(nearSpend(now) ? "salmon, which means Unlock" : nearGoal(now) ? "gold, which means the Daily goal" : null);
</script>

<Sheet {onclose} label="color-title">
  <div class="head"><h2 id="color-title">{title}</h2><span class="now" style="background: {now}"></span></div>
  {#if retired}<p class="lead">This color is too close to {retired}, so it's no longer offered. Pick another.</p>{/if}
  <div class="grid" style="--cols: {PALETTE[0].length}" role="radiogroup" aria-label="Colors">
    {#each PALETTE.flat() as swatch}
      <button class="swatch" class:on={swatch.color === now} style="background: {swatch.color}"
        role="radio" aria-checked={swatch.color === now} aria-label={swatch.name}
        onclick={() => onpick(swatch.color)}></button>
    {/each}
  </div>
  <div class="actions">
    {#if fallback}
      <button class="btn small reset" onclick={() => onpick(null)}><span class="now small" style="background: {fallback}"></span>Default color</button>
    {/if}
    <button class="btn ghost close" onclick={onclose}>Close</button>
  </div>
</Sheet>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; max-width: 440px; }
  h2 { margin: 0; font-size: 18px; }
  .now { width: 22px; height: 22px; border-radius: 50%; }
  .now.small { width: 14px; height: 14px; }
  .grid { display: grid; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); gap: 8px; max-width: 440px; }
  .swatch { aspect-ratio: 1; min-height: 28px; border-radius: 50%; border: 0; padding: 0; cursor: pointer; }
  .swatch.on { outline: 3px solid var(--ink); outline-offset: 2px; }
  .swatch:focus-visible { outline: 3px solid var(--voucher); outline-offset: 2px; }
  .actions { display: flex; align-items: center; gap: 10px; max-width: 440px; }
  .close { margin-left: auto; }
</style>
