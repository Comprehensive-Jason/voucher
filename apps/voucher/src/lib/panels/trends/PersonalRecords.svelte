<script lang="ts">
  // What are my bests, to try to beat? Records only go up; one set today is
  // marked New.
  import TrendCard from "$core/components/TrendCard.svelte";
  import { clock, shortDate } from "$core/time";
  import { goalRuns, mondayOf } from "$core/trends";
  import { styleOf } from "$core/sources";
  import ScrollCue from "$core/components/ScrollCue.svelte";
  import { fitsSlot } from "$core/fit.svelte";
  const fit = fitsSlot();
  let list = $state<HTMLDivElement>();
  import type { DayTotal } from "$core/types";

  let { history, timeZone }: { history: DayTotal[]; timeZone: string } = $props();
  const today = $derived(history.at(-1)?.day ?? "");
  const date = (day: string) => shortDate(day, today);
  const best = <T,>(list: T[], score: (t: T) => number) => list.reduce<T | null>((a, b) => (a === null || score(b) > score(a) ? b : a), null);

  const records = $derived.by(() => {
    const out: { name: string; value: string; when: string; day?: string }[] = [];
    const most = best(history, (d) => d.earned);
    if (most && most.earned) out.push({ name: "Most Vouchers in a Day", value: String(most.earned), when: date(most.day), day: most.day });
    const run = best(goalRuns(history), (r) => r.length);
    if (run) out.push({ name: "Longest streak", value: `${run.length} ${run.length === 1 ? "Day" : "Days"}`, when: `to ${date(run.end)}`, day: run.end });
    // A week's goal Days: its last one is the Day that set its count, as a streak's last is.
    const weeks = new Map<string, string[]>();
    for (const d of history) if (d.goal_met) weeks.set(mondayOf(d.day), [...(weeks.get(mondayOf(d.day)) ?? []), d.day]);
    const week = best([...weeks.entries()], ([, days]) => days.length);
    if (week) out.push({ name: "Most goal Days in a week", value: `${week[1].length} of 7`, when: `Week of ${date(week[0])}`, day: week[1].at(-1) });
    const late = best(history.filter((d) => d.first_tear), (d) => { const [h, m] = clock(d.first_tear!, timeZone).split(":").map(Number); return (h < 6 ? h + 24 : h) * 60 + m; });
    if (late) out.push({ name: "Latest first Unlock", value: clock(late.first_tear!, timeZone), when: date(late.day), day: late.day });
    const sources = history.flatMap((d) => Object.entries(d.by_source ?? {}).map(([id, n]) => ({ d, id, n })));
    const src = best(sources, (s) => s.n);
    if (src) out.push({ name: `Most from one source`, value: `${src.n} ${styleOf(src.id).name}`, when: date(src.d.day), day: src.d.day });
    return out;
  });
</script>

<TrendCard title="Personal records">
  <div class="frame" class:fit>
  <!-- Its rows, so one that grows (a longer source name) recounts. -->
  <ScrollCue target={list} rows=".rec" />
  <div class="list" class:fit bind:this={list}>
    {#each records as r (r.name)}
      <div class="rec">
        <span class="name">{r.name}{#if r.day === today}<em>New</em>{/if}</span>
        <b>{r.value}</b>
        <span class="when">{r.when}</span>
      </div>
    {:else}
      <p class="empty">Records show once there's a little history.</p>
    {/each}
  </div>
  </div>
</TrendCard>

<style>
  /* In a tablet slot the list takes the spare height and scrolls, under pills for what's out of view. */
  .frame { position: relative; display: flex; flex-direction: column; }
  .frame.fit { flex: 1; min-height: 0; }
  .list.fit { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; }
  .list.fit::-webkit-scrollbar { display: none; }
  .list { position: relative; display: flex; flex-direction: column; }
  .rec { display: grid; grid-template-columns: minmax(0, 1fr) auto; grid-template-rows: auto auto; column-gap: 12px; padding: 4px 0; border-top: 1px solid var(--divider); }
  .rec:first-child { border-top: 0; }
  .name { font-size: 13.5px; display: flex; align-items: center; gap: 8px; }
  .name em { font: 700 10px var(--mono); font-style: normal; letter-spacing: .08em; text-transform: uppercase; color: var(--ground); background: var(--goal); border-radius: 999px; padding: 1px 7px; }
  .rec b { grid-row: span 2; align-self: center; font: 700 16px var(--mono); color: var(--goal); text-align: right; }
  .when { font: 500 11px var(--mono); color: var(--muted); }
</style>
