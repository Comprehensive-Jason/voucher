<script lang="ts">
  import { stripOf } from "../headstrip";
  // The date switcher, ‹ label ›, as a pill the same height and shape as the
  // Today button beside it (the two are a pair). One look everywhere; the
  // card decides what a step is. With `onpick`, the label is a button too,
  // for the switches a card has no room to show (CardHead).
  // `short` is the same date in fewer letters, shown when the label is cut off.
  let { label, short, back, forward, onback, onforward, onpick, open = false }: { label: string; short?: string; back: boolean; forward: boolean; onback: () => void; onforward: () => void; onpick?: () => void; open?: boolean } = $props();
  /** A label ending in a date, in two parts ("Week of", "2025-09-14"): without room for both, only the date shows. */
  const parts = $derived(/^(.+) ((?:\d{4}-)?\d\d-\d\d)$/.exec(label)?.slice(1));

  // Checked whenever the label or the room for it changes: the whole label is
  // put back and measured, then swapped for the short one if it's cut off,
  // all before the screen is drawn.
  let nav = $state<HTMLElement>();
  let whole = $state<HTMLElement>();
  let brief = $state<HTMLElement>();
  $effect(() => {
    const el = whole, other = brief, row = nav?.parentElement;
    if (!el || !other || !row) return;
    label;
    const check = () => {
      el.hidden = false; other.hidden = true;
      const cut = el.scrollWidth > el.clientWidth + 1;
      el.hidden = cut; other.hidden = !cut;
    };
    check();
    const resized = new ResizeObserver(check);
    // The heading is only as wide as what's in it, so the room is the strip's,
    // less the tab's; the heading itself changes when the Today button comes or goes.
    const strip = stripOf(row);
    for (const room of [row, nav!, ...(strip ? [strip, ...strip.querySelectorAll(".tab")] : [])]) resized.observe(room);
    return () => { resized.disconnect(); el.hidden = false; };
  });
</script>

{#snippet name()}{#if parts}<span class="label dated" aria-label={label}><span>{parts[0]}&nbsp;</span><span>{parts[1]}</span></span>{:else}<span class="label" bind:this={whole}>{label}</span>{#if short}<span class="label" aria-label={label} hidden bind:this={brief}>{short}</span>{/if}{/if}{/snippet}

<div class="datenav" bind:this={nav}>
  <button class="nav pressdim" aria-label="Earlier" disabled={!back} onclick={onback}>
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M15 6l-6 6 6 6" /></svg>
  </button>
  {#if onpick}
    <button class="pick pressdim" aria-expanded={open} aria-label="{label}, change the range" onclick={onpick}>
      {@render name()}
      <svg class:open width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 9l7 7 7-7" /></svg>
    </button>
  {:else}{@render name()}{/if}
  <button class="nav pressdim" aria-label="Later" disabled={!forward} onclick={onforward}>
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6" /></svg>
  </button>
</div>

<style>
  .datenav { flex: 0 1 auto; display: inline-flex; align-items: center; height: 28px; padding: 0 2px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); min-width: 0; max-width: 100%; }
  .nav { flex: none; width: 24px; height: 24px; padding: 0; display: flex; align-items: center; justify-content: center; border: 0; border-radius: 999px; background: none; color: var(--muted); cursor: pointer; transition: opacity var(--t-base), color var(--t-base), background-color var(--t-base), var(--press); }
  .nav:disabled { opacity: .3; cursor: default; }
  .pick { flex: 1 1 auto; min-width: 0; height: 28px; padding: 0; display: flex; align-items: center; justify-content: center; gap: 1px; border: 0; border-radius: 8px; background: none; color: var(--ink); cursor: pointer; }
  .pick .label { flex: 0 1 auto; padding-inline: 2px; }
  .pick svg { flex: none; color: var(--muted); transition: transform var(--t-quick) var(--ease-out); }
  .pick svg.open { transform: rotate(180deg); }
  .nav:focus-visible, .pick:focus-visible { outline: 2px solid var(--voucher); outline-offset: -2px; }
  /* The Today pill's type, so the pair reads as one set. */
  .label { flex: 1 1 auto; text-align: center; font: 700 12px var(--font); color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding: 0 4px; }
  /* The date wraps to a second line when it must, and the one line there's height for shows the last. */
  .dated { display: flex; flex-wrap: wrap; justify-content: center; align-content: flex-end; height: 1.25em; line-height: 1.25; }
</style>
