<script lang="ts">
  // Every card's heading, one line, the same everywhere, in the strip beside
  // the card's tab (headstrip.ts): the Today button (once the card has moved
  // off today), the date switcher, and the card's switches. A card with no
  // room for all of it side by side shows the date, and tapping that drops
  // the switches just below. The Today button stays beside the date while
  // there's room for the two, and drops below with the switches once there
  // isn't. The card's name is on the tab; `title` is for screen readers.
  import type { Snippet } from "svelte";
  import DateNav from "./DateNav.svelte";
  import TodayButton from "./TodayButton.svelte";
  import { stripOf, toStrip } from "../headstrip";

  type Nav = { label: string; short?: string; back: boolean; forward: boolean; onback: () => void; onforward: () => void };
  let { title, nav, today, tools }: { title?: string; nav?: Nav | null; today?: { show: boolean; onclick: () => void }; tools?: Snippet } = $props();

  /** The widths a heading plans for, in px: the date switcher around a short
   *  date, most dates, and a long one, and the Today button as its arrow and with its
   *  word. Fixed, not what's showing, so stepping through dates or leaving
   *  today never changes how the heading is laid out. */
  const DATE = { short: 118, steady: 136, long: 152 }, TODAY = { arrow: 34, word: 78 };
  const GAPS = 12;
  /** No room for the switches beside the date: they drop below it. */
  let compact = $state(false);
  /** Room for the Today button beside the date, even with the switches dropped below. */
  let beside = $state(true);
  /** Room for the Today button's word. */
  let worded = $state(false);
  /** The date switcher's least width: what most dates need, or the room there is, so its arrows stay put as you step. */
  let steady = $state(0);
  /** The switches are showing, below the strip. */
  let open = $state(false);
  let head = $state<HTMLElement>();
  let switches = $state<HTMLElement>();
  /** Its own value, so a new date alone doesn't measure everything again. */
  const dated = $derived(!!nav);
  $effect(() => {
    const strip = head && stripOf(head), tab = strip?.querySelector<HTMLElement>(".tab");
    if (!head || !strip || !tab) return;
    const el = head, sw = switches, date = dated;
    const check = () => {
      // The switches' width is the one they have in the strip, so they go back there
      // to be measured, with no transition, or they'd flash on their way out again.
      if (sw) sw.style.transition = "none";
      el.classList.remove("compact");
      const need = (sw?.lastElementChild as HTMLElement | null | undefined)?.offsetWidth ?? 0;
      const free = strip.clientWidth - tab.offsetWidth - GAPS;
      compact = date && !!sw && free - need < DATE.short + TODAY.arrow;
      // Dropped below, the switches leave their room to the date and the Today button.
      const room = compact ? free : free - need;
      beside = !compact || room >= DATE.short + TODAY.arrow;
      worded = room >= (date ? DATE.long : 0) + TODAY.word;
      steady = Math.max(0, Math.min(DATE.steady, beside ? room - (worded ? TODAY.word : TODAY.arrow) : room));
      el.classList.toggle("compact", compact);
      if (sw) { void sw.offsetWidth; sw.style.transition = ""; }
      if (!compact) open = false;
    };
    check();
    const resized = new ResizeObserver(check);
    // The switches too: they change width when the font arrives, or with their labels.
    for (const box of [strip, tab, sw?.lastElementChild]) if (box) resized.observe(box);
    return () => resized.disconnect();
  });
  /** Focus that was on a switch goes back to the date that opened them. */
  function close() {
    if (open && switches?.contains(document.activeElement)) head?.querySelector<HTMLElement>(".pick")?.focus();
    open = false;
  }
  /** Today beside the date, with the switches open below: they close as a tap on one would, and focus goes to the date, as the button goes. */
  function back(go: () => void) {
    if (open) { open = false; head?.querySelector<HTMLElement>(".pick")?.focus(); }
    go();
  }
  /** A tap, or a Tab, to something outside. */
  const away = (to: EventTarget | null) => { if (open && to && !head?.contains(to as Node)) open = false; };
</script>

<svelte:window onpointerdown={(e) => away(e.target)} onkeydown={(e) => { if (e.key === "Escape") close(); }} />

{#if nav || tools}
  <div class="cardhead" class:compact aria-label={title} style="--steady: {steady}px" bind:this={head} onfocusout={(e) => away(e.relatedTarget)} use:toStrip>
    {#if today && beside}<TodayButton show={today.show} onclick={() => back(today.onclick)} short={!worded} />{/if}
    {#if nav}<DateNav {...nav} {open} onpick={compact ? () => (open = !open) : undefined} />{/if}
    {#if tools}
      <!-- Dropped below, a tap on any of them has done its job, so they go. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="switches" class:open inert={compact && !open} bind:this={switches} onclick={close}>
        {#if today && !beside}<TodayButton show={today.show} onclick={today.onclick} />{/if}
        {@render tools()}
      </div>
    {/if}
  </div>
{/if}

<style>
  .cardhead { flex: 0 1 auto; min-width: 0; margin-left: auto; padding-right: 7px; display: flex; align-items: center; gap: 4px; }
  .switches { flex: none; display: flex; align-items: center; gap: 6px; }
  /* The controls lie flat on the strip, with no pill of their own. */
  .cardhead > :global(.datenav), .cardhead:not(.compact) > .switches > :global(.zoom) { border: 0; background: none; padding: 0; }
  .cardhead > :global(.datenav) { min-width: var(--steady); }
  .cardhead > :global(.datenav .nav) { width: 21px; }
  .cardhead:not(.compact) > .switches > :global(.zoom button) { height: 22px; padding: 0 6px; }
  .cardhead > :global(.today) { height: 22px; }
  .cardhead > .switches > :global(.iconbtn) { width: 30px; height: 26px; min-height: 0; border: 0; background: none; }
  /* The narrowest phones: four ranges beside a name. */
  @media (max-width: 375px) { .cardhead { padding-right: 5px; } .cardhead:not(.compact) > .switches > :global(.zoom button) { padding: 0 5px; } }
  /* Below the strip, the same switches with their pill, floating over the chart.
     ui-lint-allow press: the box only hears its buttons' taps. */
  .compact > .switches { position: absolute; top: calc(100% + 6px); right: 8px; opacity: 0; visibility: hidden; transition: opacity var(--t-quick), visibility var(--t-quick); }
  .compact > .switches.open { opacity: 1; visibility: visible; }
  .compact > .switches > :global(*) { box-shadow: 0 4px 14px var(--shadow); }
</style>
