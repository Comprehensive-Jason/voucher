<script lang="ts">
  // The top of every card's slot, the same in both apps and at every size:
  // the card's name on a tab growing out of its top edge, and beside it a
  // strip, as of the folder's back, that the card's heading moves into
  // (CardHead, headstrip.ts). So neither costs the card a row. The slot
  // around it is marked `data-slot`, which gives it the room (theme.css).
  // The whole of it is what you hold to arrange the cards. `still` is while
  // they're being arranged: nothing on it takes a tap, except a card's tabs
  // when it has more than one, so its explanation can follow either.
  import type { Panel } from "../arrangement.svelte";
  import CardTab from "./CardTab.svelte";
  let { panel, still = false }: { panel: Panel; still?: boolean } = $props();
  /** A strip narrower than this takes the panel's shorter name, if it has one. */
  const NARROW = 420;
  let width = $state(0);
  let top = $state<HTMLDivElement>();
  // The heading arrives from the card (headstrip.ts), so it's made inert here
  // whenever it's in the strip, not in markup.
  $effect(() => {
    const el = top, off = still, tabs = !!panel.tabs;
    if (!el || !off) return;
    const apply = () => { for (const child of el.children) (child as HTMLElement).inert = off && !(tabs && child.classList.contains("tab")); };
    apply();
    const watch = new MutationObserver(apply);
    watch.observe(el, { childList: true });
    return () => { watch.disconnect(); for (const child of el.children) (child as HTMLElement).inert = false; };
  });
</script>

<div class="top" class:still data-strip bind:this={top} bind:clientWidth={width}>
  <span class="tab">{#if panel.tabs}<panel.tabs />{:else}<CardTab name={width < NARROW ? panel.tab ?? panel.name : panel.name} />{/if}</span>
</div>

<style>
  /* The strip's bottom line is the card's top border. Its left end is under the tab. */
  .top { position: absolute; z-index: 1; inset: 0 0 auto; height: 31px; display: flex; align-items: center; }
  .top::before { content: ""; position: absolute; z-index: -1; inset: 0 0 0 8px; box-sizing: border-box; border: 1px solid var(--line); border-radius: 10px 18px 0 0; background: var(--ground); }
  .tab { flex: none; }
  /* The name and heading are for holding, so a hold there doesn't select text or open the browser's menu. */
  .top { user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; }
  /* The card's controls fade back with the card; its name stays as it always reads, over the explanation's top edge. */
  .top > :global(.cardhead) { transition: opacity var(--t-base); }
  .still { z-index: 6; }
  .still > :global(.cardhead) { opacity: .5; }
</style>
