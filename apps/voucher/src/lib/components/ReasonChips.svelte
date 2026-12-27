<script lang="ts">
  // "Why now?", just after an Unlock from this screen: one optional tap that
  // Trends' Why you unlock card counts. It goes after a minute and a half if
  // ignored, and a tap shows "Kept" before it goes. A tear that carries on an
  // Unlock keeps the last reason by itself (the Ledger does that), so it asks
  // "Still bored?" with that one marked, and a tap is only for another.
  // Unlocks from the phone's notification, tile, or widget ask the same in a
  // notification instead.
  import { slide, fade } from "svelte/transition";
  import { easeOut, ms } from "$core/motion";
  import { REASONS, giveReason, whyQuestion } from "$core/notes.svelte";

  let { tornAt, kept }: { tornAt: number; kept: string | null } = $props();
  let open = $state(false);
  let picked = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!tornAt) return;
    open = true; picked = null;
    clearTimeout(timer);
    timer = setTimeout(() => (open = false), 90_000);
    return () => clearTimeout(timer);
  });

  async function pick(reason: string) {
    picked = reason;
    try { await giveReason(reason); } catch { /* optional; nothing to redo */ }
    clearTimeout(timer);
    timer = setTimeout(() => (open = false), 1200);
  }
</script>

{#if open}
  <div class="why" transition:slide={{ duration: ms("move"), easing: easeOut }}>
    <div class="inner">
      <span class="cap q">{picked ? "Kept" : whyQuestion(kept)}</span>
      <div class="chips">
        {#each REASONS as r (r)}
          <button class:on={picked ? picked === r : kept === r.toLowerCase()} disabled={picked !== null && picked !== r} onclick={() => pick(r)}>{r}</button>
        {/each}
      </div>
      {#if !picked}<button class="iconbtn small bare skip" aria-label="Skip" in:fade={{ duration: ms("base") }} onclick={() => (open = false)}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>{/if}
    </div>
  </div>
{/if}

<style>
  .inner { position: relative; display: flex; flex-direction: column; gap: 8px; padding: 12px 40px 12px 14px; border-radius: 16px; background: var(--surface); border: 1px solid var(--line); }
  .q { color: var(--muted); }
  .skip { position: absolute; top: 6px; right: 6px; }
</style>
