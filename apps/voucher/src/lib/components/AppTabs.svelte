<script lang="ts">
  // Distraction time's name on the phone: two folder tabs, Distractions and
  // All apps, in the line the other cards use for their one name, so the
  // switch between them takes no height from the card. All apps' device switch
  // ends the line. Each tab takes taps a little above and below itself, since
  // the line is only 20px tall; holding one arranges the cards, as on any name.
  import CardTab from "$core/components/CardTab.svelte";
  import { appTime } from "$lib/appTime.svelte";
  import DeviceSwitch from "./DeviceSwitch.svelte";
  const TABS = [{ all: false, name: "Distractions" }, { all: true, name: "All apps" }];
</script>

<span class="tabs" role="group" aria-label="Which apps">
  {#each TABS as t (t.all)}
    <button class:on={appTime.all === t.all} aria-pressed={appTime.all === t.all} onclick={() => (appTime.all = t.all)}><CardTab name={t.name} behind={appTime.all !== t.all} /></button>
  {/each}
  {#if appTime.all}<span class="device"><DeviceSwitch named /></span>{/if}
</span>

<style>
  .tabs { display: flex; align-items: flex-start; }
  button { --press-scale: 1; position: relative; flex: none; height: 21px; padding: 0; border: 0; background: none; cursor: pointer; }
  /* The second tab starts under the first one's ramp. */
  button + button { margin-left: -18px; }
  button.on { z-index: 1; }
  button.on :global(.name) { color: var(--ink); }
  button::after { content: ""; position: absolute; inset: -7px 9px -10px 0; }
  button + button::after { inset: -7px 0 -10px 9px; }
  button:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; border-radius: 10px 10px 0 0; }
  .device { min-width: 0; margin-left: auto; padding: 0 10px 0 2px; display: flex; }
</style>
