<script lang="ts">
  // How far each kind of finding is from enough Days: a dot and name, a bar
  // filled in the source's color, and the count. Insights' and What goes with
  // a good Day's empty states both use it. In a fitted card it scrolls.
  import type { Meter } from "./index";
  let { meters, fit = false }: { meters: Meter[]; fit?: boolean } = $props();
</script>

<div class="meters" class:fit class:scrolly={fit}>
  {#each meters as m, i (i)}
    <div class="meter">
      <span class="who"><i style="background: {m.color}"></i><span>{m.name}</span></span>
      <span class="bar"><i style="width: {Math.min(1, m.n / m.of) * 100}%; background: {m.color}"></i></span>
      <span class="count">{m.label}</span>
    </div>
  {/each}
</div>

<style>
  /* One grid for every meter, so the bars start and end in line. */
  .meters { display: grid; grid-template-columns: minmax(0, 150px) minmax(40px, 1fr) auto; grid-auto-rows: max-content; align-items: center; gap: 8px 10px; }
  .meters.fit { flex: 1; min-height: 0; }
  .meter { display: contents; }
  .who { display: flex; align-items: center; gap: 6px; min-width: 0; font-size: 13.5px; color: var(--ink); }
  .who i { flex: none; width: 7px; height: 7px; border-radius: 50%; }
  .who span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .count { font: 500 11px var(--mono); color: var(--muted); white-space: nowrap; }
  @container card (max-width: 420px) { .meters { grid-template-columns: minmax(0, 110px) minmax(30px, 1fr) auto; } }
</style>
