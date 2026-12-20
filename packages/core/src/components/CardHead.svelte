<script lang="ts">
  // Every tile's heading, one line, the same everywhere: on the left the
  // title, or on a dated card its date switcher in the title's place (the
  // name stays on the tile for screen readers); on the right, the Today
  // button first (once the card has moved off today), then the card's
  // switches. The whole heading is what you hold to drag a card (it keeps
  // the class `cardhead`).
  //
  // On the phone it sits in the strip beside the card's tab instead
  // (headstrip.ts), where there's room for one control. A card with both a
  // date switcher and switches shows the switcher, and tapping its date drops
  // the switches and the Today button just below.
  import type { Snippet } from "svelte";
  import DateNav from "./DateNav.svelte";
  import TodayButton from "./TodayButton.svelte";
  import { fade } from "svelte/transition";
  import { fitsSlot } from "../fit.svelte";
  import { inStrip, toStrip } from "../headstrip";
  import { ms } from "../motion";
  /** On the tablet the card's name is on a tab above its edge, so the heading leaves it out. */
  const tabbed = fitsSlot();
  const strip = inStrip();

  type Nav = { label: string; short?: string; back: boolean; forward: boolean; onback: () => void; onforward: () => void };
  let { title, nav, today, tools }: { title?: string; nav?: Nav | null; today?: { show: boolean; onclick: () => void }; tools?: Snippet } = $props();

  /** The switches are showing, below the strip. */
  let open = $state(false);
  let head = $state<HTMLElement>();
  const away = (e: Event) => { if (open && !head?.contains(e.target as Node)) open = false; };
</script>

<svelte:window onpointerdown={strip ? away : undefined} onkeydown={strip ? (e) => { if (e.key === "Escape") open = false; } : undefined} />

{#if strip}
  {#if nav || tools}
    <div class="cardhead strip" aria-label={title} bind:this={head} use:toStrip>
      {#if nav && tools}
        <DateNav {...nav} {open} onpick={() => (open = !open)} />
        {#if open}
          <!-- A tap on any of them has done its job, so it closes. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="drop" onclick={() => (open = false)} transition:fade={{ duration: ms("quick") }}>
            {#if today}<TodayButton show={today.show} onclick={today.onclick} />{/if}
            {@render tools()}
          </div>
        {/if}
      {:else}
        {#if today}<TodayButton show={today.show} onclick={today.onclick} short />{/if}
        {#if nav}<DateNav {...nav} />{:else if tools}{@render tools()}{/if}
      {/if}
    </div>
  {/if}
{:else if nav || tools || (title && !tabbed)}
<div class="cardhead" aria-label={title}>
  {#if nav}<DateNav {...nav} />{:else if title && !tabbed}<span class="cap title">{title}</span>{:else}<span></span>{/if}
  {#if tools || today}
    <div class="tools">
      {#if today}<TodayButton show={today.show} onclick={today.onclick} />{/if}
      {#if tools}{@render tools()}{/if}
    </div>
  {/if}
</div>
{/if}

<style>
  .cardhead { flex: none; }
  .title { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tools { display: flex; align-items: center; gap: 8px; margin-left: auto; }
  /* In the strip the controls lie flat on it, with no pill of their own. */
  .strip { flex: 0 1 auto; min-width: 0; min-height: 0; margin-left: auto; padding-right: 7px; gap: 4px; }
  .strip > :global(.datenav), .strip > :global(.zoom) { border: 0; background: none; padding: 0; }
  .strip > :global(.datenav .nav) { width: 21px; }
  .strip > :global(.zoom button) { height: 22px; padding: 0 6px; }
  .strip > :global(.today) { height: 22px; }
  /* The narrowest phones: four ranges beside a name. */
  @media (max-width: 375px) { .strip { padding-right: 5px; } .strip > :global(.zoom button) { padding: 0 5px; } }
  /* Below the strip, the same switches as on any card, floating over the chart. */
  .drop { position: absolute; top: calc(100% + 6px); right: 8px; display: flex; align-items: center; gap: 6px; }
  .drop > :global(*) { box-shadow: 0 4px 14px var(--shadow); }
  @container card (max-width: 340px) { .cardhead, .cardhead .tools { gap: 6px; } }
</style>
