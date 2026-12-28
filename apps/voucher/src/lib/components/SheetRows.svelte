<script lang="ts">
  // A sheet's rows of facts, a name at the left of each and its value at the
  // right: each row is a `.r`, its name an `.l`, and a value in figures an `.n`.
  import type { Snippet } from "svelte";
  let { night = false, children }: { night?: boolean; children: Snippet } = $props();
</script>

<div class="rows" class:night>{@render children()}</div>

<style>
  .rows { background: var(--raised); border-radius: 14px; padding: 4px 14px; }
  .rows.night { background: var(--night-raised); }
  .rows :global(.r) { display: flex; align-items: center; gap: 10px; min-height: 44px; font-size: 14px; }
  .rows :global(.r + .r) { border-top: 1px solid var(--line); }
  .night :global(.r + .r) { border-color: var(--night-voucher); }
  .rows :global(.l) { flex: 1; color: var(--muted); }
  .night :global(.l) { color: var(--night-ink); }
  .rows :global(.n) { font-size: 13px; white-space: nowrap; }
</style>
