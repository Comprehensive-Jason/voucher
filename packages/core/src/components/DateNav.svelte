<script lang="ts">
  // The date switcher, ‹ label ›, as a pill the same height and shape as the
  // Today button beside it (the two are a pair). One look everywhere; the
  // card decides what a step is.
  let { label, back, forward, onback, onforward }: { label: string; back: boolean; forward: boolean; onback: () => void; onforward: () => void } = $props();
  /** A label ending in a date, in two parts ("Week of", "2025-09-14"): without room for both, only the date shows. */
  const parts = $derived(/^(.+) ((?:\d{4}-)?\d\d-\d\d)$/.exec(label)?.slice(1));
</script>

<div class="datenav">
  <button class="nav pressdim" aria-label="Earlier" disabled={!back} onclick={onback}>
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M15 6l-6 6 6 6" /></svg>
  </button>
  {#if parts}<span class="label dated" aria-label={label}><span>{parts[0]}&nbsp;</span><span>{parts[1]}</span></span>{:else}<span class="label">{label}</span>{/if}
  <button class="nav pressdim" aria-label="Later" disabled={!forward} onclick={onforward}>
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6" /></svg>
  </button>
</div>

<style>
  .datenav { flex: 0 1 auto; display: inline-flex; align-items: center; height: 28px; padding: 0 2px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); min-width: 0; max-width: 100%; }
  .nav { flex: none; width: 24px; height: 24px; padding: 0; display: flex; align-items: center; justify-content: center; border: 0; border-radius: 999px; background: none; color: var(--muted); cursor: pointer; transition: opacity var(--t-base), color var(--t-base), background-color var(--t-base), var(--press); }
  .nav:disabled { opacity: .3; cursor: default; }
  /* The Today pill's type, so the pair reads as one set. */
  .label { font: 700 12px var(--font); color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding: 0 4px; }
  /* The date wraps to a second line when it must, and the one line there's height for shows the last. */
  .dated { display: flex; flex-wrap: wrap; justify-content: center; align-content: flex-end; height: 1.25em; line-height: 1.25; }
</style>
