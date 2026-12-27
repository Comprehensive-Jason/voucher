<script lang="ts">
  // Things beside the rules rather than rules: the wallpaper and watch preview,
  // the Days export, the keyboard shortcuts, what another device needs to
  // connect, and the installed version. Rules' fourth column on the tablet,
  // its fourth tab on the phone.
  import { actionFailed } from "$core/toast.svelte";
  import { accessCode, connection, exportDays, installedVersion } from "$lib/device";
  import { onDestroy } from "svelte";
  import RulesColumn from "$lib/components/RulesColumn.svelte";
  import RulesCard from "$lib/components/RulesCard.svelte";
  import { canOpenFromAnywhere, shortcutsSheet } from "$lib/shortcuts.svelte";

  let { heading = false }: { heading?: boolean } = $props();
  let exporting = $state(false);

  /** The Ledger's address and this device's access code, shown on request for
   *  setting up another device, and hidden again after a minute. */
  const SHOWN_MS = 60_000;
  let shown = $state<{ address: string | null; code: string | null } | null>(null);
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  /** Bumped by every tap and on leaving, so a read that answers late (after
   *  a hide, a second tap, or leaving the page) is dropped, never shown. */
  let generation = 0;
  function hide() {
    generation++;
    clearTimeout(hideTimer);
    shown = null;
  }
  async function toggleCode() {
    if (shown) { hide(); return; }
    const mine = ++generation;
    try {
      const [address, code] = await Promise.all([connection(), accessCode()]);
      if (mine !== generation) return;
      shown = { address, code };
      clearTimeout(hideTimer);
      hideTimer = setTimeout(hide, SHOWN_MS);
    } catch (e) {
      if (mine === generation) actionFailed(e, "The access code couldn't be read.");
    }
  }
  onDestroy(hide);

  /** Where the last export was saved on a PC, shown under the row for a
   *  minute so a save is never silent. */
  let savedTo = $state<string | null>(null);
  let savedTimer: ReturnType<typeof setTimeout> | undefined;
  async function exportCsv() {
    exporting = true;
    savedTo = null;
    clearTimeout(savedTimer);
    try {
      savedTo = await exportDays();
      if (savedTo) savedTimer = setTimeout(() => (savedTo = null), SHOWN_MS);
    } catch (e) { actionFailed(e, "The export didn't save."); }
    exporting = false;
  }
  onDestroy(() => clearTimeout(savedTimer));
</script>

<RulesColumn title="Extras" column={heading}>
  <RulesCard row href="/rules/preview">
    <span class="rowtext">
      <span class="rowname">Wallpaper and watch preview</span>
      <span class="rowsub">Today's numbers on the wallpaper and watch Tile</span>
    </span>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6" /></svg>
  </RulesCard>
  <RulesCard row onclick={exportCsv} disabled={exporting}>
    <span class="rowtext">
      <span class="rowname">Export every Day (CSV)</span>
      {#if savedTo}
        <span class="rowsub shown">Saved to {savedTo}</span>
      {:else}
        <span class="rowsub">{exporting ? "Exporting…" : "One row per Day since the first, for a spreadsheet"}</span>
      {/if}
    </span>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11M7 10l5 5 5-5M5 20h14" /></svg>
  </RulesCard>
  <RulesCard row onclick={() => (shortcutsSheet.open = true)}>
    <span class="rowtext">
      <span class="rowname">Keyboard shortcuts</span>
      <span class="rowsub">{canOpenFromAnywhere ? "Every key, and one that opens Voucher from anywhere" : "Every key, for a keyboard attached to this device"}</span>
    </span>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="18" height="12" rx="2" /><path d="M7 10h.01M11 10h.01M15 10h.01M7 14h10" /></svg>
  </RulesCard>
  <RulesCard row onclick={toggleCode} label={shown ? "Hide the address and access code" : "Show the address and access code"}>
    <span class="rowtext">
      <span class="rowname">Connect another device</span>
      {#if shown}
        <span class="rowsub mono shown">{shown.address ?? "Not connected yet"}</span>
        <span class="rowsub mono code shown">{shown.code ?? "No access code saved on this device"}</span>
      {:else}
        <span class="rowsub">Shows this Ledger's address and access code</span>
      {/if}
    </span>
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      {#if shown}<path d="M3 3l18 18M10.6 10.6a2 2 0 0 0 2.8 2.8M9.4 5.2A9.8 9.8 0 0 1 12 5c5 0 9 4.5 10 7a12.6 12.6 0 0 1-2.6 3.6M6.1 6.1C3.8 7.6 2.4 9.9 2 12c1 2.5 5 7 10 7a9.7 9.7 0 0 0 4.4-1" />
      {:else}<path d="M2 12c1-2.5 5-7 10-7s9 4.5 10 7c-1 2.5-5 7-10 7S3 14.5 2 12z" /><circle cx="12" cy="12" r="3" />{/if}
    </svg>
  </RulesCard>
  {#await installedVersion() then version}
    <RulesCard row>
      <span class="rowtext"><span class="rowname">Version</span></span>
      <span class="version">{version}</span>
    </RulesCard>
  {/await}
</RulesColumn>

<style>
  /* Four columns are narrow, so descriptions wrap rather than cut off. */
  .rowsub { white-space: normal; line-height: 1.35; }
  /* The code is read off this screen and typed on another device. */
  .code { color: var(--ink); font-weight: 700; letter-spacing: 0.04em; }
  .version { font: 500 13.5px var(--mono); color: var(--muted); user-select: text; }
  /* Every character has to be readable, so the shown values wrap instead of cutting off. */
  .shown { white-space: normal; overflow: visible; overflow-wrap: anywhere; }
</style>
