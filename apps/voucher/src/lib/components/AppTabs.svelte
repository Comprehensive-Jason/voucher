<script lang="ts">
  // Distraction time's name on the phone: two folder tabs, Distractions and
  // All apps, in the line the other cards use for their one name, so the
  // switch between them takes no height from the card. Each tab takes taps a
  // little above and below itself, since the line is only 20px tall; holding
  // one arranges the cards, as on any name.
  import CardTab from "$core/components/CardTab.svelte";
  import { appTime } from "$lib/appTime.svelte";
  const TABS = [{ all: false, name: "Distractions" }, { all: true, name: "All apps" }];
</script>

<span class="tabs" role="group" aria-label="Which apps">
  {#each TABS as t, i (t.all)}
    <button class:on={appTime.all === t.all} aria-pressed={appTime.all === t.all} onclick={() => (appTime.all = t.all)}><CardTab name={t.name} behind={appTime.all !== t.all} along={i > 0} /></button>
  {/each}
</span>

<style>
  .tabs { display: flex; align-items: flex-start; }
  /* Only the tap areas below take taps, so each tab takes its own side of the overlap. */
  button { --press-scale: 1; pointer-events: none; position: relative; flex: none; height: 21px; padding: 0; border: 0; background: none; cursor: pointer; }
  /* The second tab's left side stands under the first one's ramp. */
  button + button { margin-left: -25px; }
  button.on { z-index: 1; }
  button.on :global(.name) { color: var(--ink); }
  button::after { content: ""; position: absolute; pointer-events: auto; inset: -7px 12px -10px 0; }
  button + button::after { inset: -7px 0 -10px 13px; }
  button:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; border-radius: 10px 10px 0 0; }
</style>
