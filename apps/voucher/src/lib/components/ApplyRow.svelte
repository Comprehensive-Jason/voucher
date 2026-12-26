<script lang="ts">
  // What a moved bar asks before anything changes: Cancel, and a button that
  // says when the change starts. Shown under the bar while its choice is open.
  import { reduced, reveal } from "$core/motion";

  let { label, disabled = false, onapply, oncancel }: {
    /** When the change starts ("Apply now", "Apply at 06:00"): applyLabel in rules.ts. */
    label: string;
    disabled?: boolean;
    /** Sends the change, resolving once the Ledger has answered. */
    onapply: () => Promise<unknown>;
    oncancel: () => void;
  } = $props();

  let applying = $state(false);
  async function apply() {
    if (applying) return;
    applying = true;
    try { await onapply(); } finally { applying = false; }
  }
  /** A bar at the foot of the screen opens its buttons below the edge: brings them up. */
  const intoView = (e: Event) => (e.currentTarget as HTMLElement).scrollIntoView({ block: "nearest", behavior: reduced() ? "auto" : "smooth" });
</script>

<div class="confirm" transition:reveal onintroend={intoView}>
  <button class="btn small" disabled={applying} onclick={oncancel}>Cancel</button>
  <button class="btn small primary" disabled={applying || disabled} onclick={apply}>{label}</button>
</div>

<style>
  .confirm { display: flex; gap: 8px; scroll-margin-bottom: 14px; }
  /* It fills the row, so the padding only matters in the narrowest column (a 1000px window). */
  .confirm .primary { flex: 1; padding: 0 4px; }
</style>
