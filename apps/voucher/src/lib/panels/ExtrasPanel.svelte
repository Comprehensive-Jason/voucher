<script lang="ts">
  // Things beside the rules rather than rules: the wallpaper and watch preview,
  // the Days export, and the keyboard shortcuts. Rules' fourth column on the
  // tablet, its fourth tab on the phone.
  import { actionFailed } from "$core/toast.svelte";
  import { exportDays } from "$lib/device";
  import RulesColumn from "$lib/components/RulesColumn.svelte";
  import RulesCard from "$lib/components/RulesCard.svelte";
  import { canOpenFromAnywhere, shortcutsSheet } from "$lib/shortcuts.svelte";

  let { heading = false }: { heading?: boolean } = $props();
  let exporting = $state(false);

  async function exportCsv() {
    exporting = true;
    try { await exportDays(); } catch (e) { actionFailed(e, "The export didn't download."); }
    exporting = false;
  }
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
      <span class="rowsub">{exporting ? "Exporting…" : "One row per Day since the first, for a spreadsheet"}</span>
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
</RulesColumn>

<style>
  /* Four columns are narrow, so descriptions wrap rather than cut off. */
  .rowsub { white-space: normal; line-height: 1.35; }
</style>
