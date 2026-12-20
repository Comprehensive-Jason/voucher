<script lang="ts">
  // All apps: which device is in view, and a tap for the next one. A button
  // with the device's outline on the tablet and Windows; `named`, its name
  // too, for the line the folder tabs are on. Green while another device is in
  // view. Nothing shows until a second device reports.
  import { wide } from "$core/wide.svelte";
  import { appTime } from "$lib/appTime.svelte";
  import { onWindows } from "$lib/device";
  let { named = false }: { named?: boolean } = $props();

  const shown = $derived(appTime.devices[appTime.id]);
  const nextName = $derived(appTime.next ? appTime.devices[appTime.next]?.name ?? "this device" : "");
  type Kind = "PC" | "tablet" | "phone";
  const kindOf = (d: typeof shown | undefined): Kind => (d ? (d.pc ? "PC" : d.tablet ? "tablet" : "phone") : onWindows ? "PC" : wide.on ? "tablet" : "phone");
  const kind = $derived(kindOf(shown));
  /** What it's called on the tabs' line: its kind, or its name when two are of a kind. */
  const name = $derived(appTime.mine ? `This ${kind}`
    : Object.values(appTime.devices).filter((d) => kindOf(d) === kind).length > 1 ? shown?.name ?? kind : kind[0].toUpperCase() + kind.slice(1));
</script>

{#if appTime.next}
  {@const next = appTime.next}
  <button class={named ? "named" : "iconbtn small"} class:other={!appTime.mine} aria-label="Showing {shown?.name ?? "this device"}. Show {nextName}" title="Show {nextName}" onclick={() => appTime.show(next)}>
    <svg width={named ? 15 : 20} height={named ? 15 : 20} viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
      {#if kind === "PC"}<rect x="3.4" y="3.8" width="13.2" height="9.2" rx="1.8" /><path d="M1.6 15.8h16.8" />{:else if kind === "tablet"}<rect x="1.8" y="3.8" width="16.4" height="12.4" rx="2.4" /><path d="M8.5 13.4h3" />{:else}<rect x="5.3" y="1.8" width="9.4" height="16.4" rx="2.4" /><path d="M9 15.4h2" />{/if}
    </svg>
    {#if named}<span>{name}</span>
      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M1.5 4h9M8 1.5 10.5 4M10.5 8h-9M4 10.5 1.5 8" /></svg>{/if}
  </button>
{/if}

<style>
  .other { color: var(--voucher); }
  .iconbtn.other { border-color: currentColor; }
  .named { position: relative; min-width: 0; height: 20px; padding: 0; display: flex; align-items: center; gap: 5px; border: 0; background: none; color: var(--muted); font: 700 11px var(--font); cursor: pointer; }
  .named.other { color: var(--voucher); }
  /* Its line is 20px tall: the taps just above and below it count too. */
  .named::after { content: ""; position: absolute; inset: -7px -10px -10px -8px; }
  .named span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .named svg { flex: none; }
  .named:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; border-radius: 6px; }
</style>
