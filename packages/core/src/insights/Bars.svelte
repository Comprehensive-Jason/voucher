<script lang="ts">
  // How sure a finding is, like a signal icon: one bar Low, two Medium,
  // three High, as on What goes with a good Day. A decorative one (a
  // legend's sample) is hidden from screen readers.
  let { level, decorative = false }: { level: 1 | 2 | 3; decorative?: boolean } = $props();
  const NAMES = ["", "Low", "Medium", "High"];
</script>

<span class="conf" role={decorative ? undefined : "img"} aria-label={decorative ? undefined : `${NAMES[level]} confidence`} aria-hidden={decorative || undefined}>
  <i class:on={level >= 1} style="height: 5px"></i><i class:on={level >= 2} style="height: 8px"></i><i class:on={level >= 3} style="height: 11px"></i>
</span>

<style>
  .conf { flex: none; display: inline-flex; align-items: flex-end; gap: 2px; height: 11px; }
  .conf i { display: block; width: 3px; border-radius: 1px; background: var(--line); }
  .conf i.on { background: var(--muted); }
</style>
