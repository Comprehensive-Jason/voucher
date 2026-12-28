<script lang="ts">
  // The Streak as a gold pill, "4 Day streak", one look everywhere it shows:
  // the Bank meter, the phone's Trends heading, and the tray.
  import Flame from "./Flame.svelte";
  // `kept` is for a sick Day's sheet, where the Streak neither grows nor ends.
  let { days, kept = false }: { days: number; kept?: boolean } = $props();
</script>

<span class="streak"><Flame />{days <= 0 ? "No streak" : kept ? `${days} ${days === 1 ? "Day" : "Days"}, kept` : `${days} Day streak`}</span>

<style>
  .streak { flex: none; display: inline-flex; align-items: center; gap: 5px; padding: 4px 10px; border-radius: 999px; background: var(--goal-wash); color: var(--goal); font-size: 12px; font-weight: 700; white-space: nowrap; }
</style>
