<script lang="ts">
  // Is meeting my goal becoming a habit? Loop Habit Tracker's idea: a score
  // that rises with each goal Day and fades slowly with misses, so one missed
  // Day dents it rather than wiping it out the way a streak does. Each Day
  // moves it 1/19th of the way toward 100% (goal met) or 0% (missed), which
  // halves a gap in about 13 Days. Ticks along the bottom mark goal Days. The
  // line ends in today's value. A label at the top right, in a lane of its
  // own over the plot, says how long a lapse (missed Days in a row, ended by
  // a goal Day) usually lasts: the median of every finished lapse, once there
  // are 3. From 9 on it gives the last 6 lapses' median instead, and the
  // earlier ones' beside it ("down from 3") when the two differ, so a miss
  // reads as information. Each finished lapse is drawn too: a red bar in the
  // tick lane where it ran, and for one longer than usual a faint red band
  // behind the line, so the long ones stand out. A legend under the chart
  // keys each mark (only those in view), and the foot line says what the
  // score is, since that can't be drawn. A sick Day leaves the score as it
  // was, and a lapse goes on past one without counting it.
  import TrendCard from "$core/components/TrendCard.svelte";
  import ChartAxis from "$core/components/ChartAxis.svelte";
  import Legend from "$core/components/Legend.svelte";
  import MarkerLines, { flagLane } from "$core/components/MarkerLines.svelte";
  import { dayOfMoment, markerKeys, notes } from "$core/notes.svelte";
  import { finishedDays } from "$core/insights";
  import { monthOf } from "$core/trends";
  import type { DayTotal } from "$core/types";
  import { drawHeight } from "$core/fit.svelte";
  let pw = $state(0), ph = $state(0);

  let { history, firstDay }: { history: DayTotal[]; firstDay: string | undefined } = $props();
  const STEP = 1 - Math.pow(0.5, 1 / 13);
  // Finished Days only; today joins once it's over.
  const days = $derived(finishedDays(history, firstDay));
  const scores = $derived.by(() => {
    let s = 0;
    return days.map((d) => (d.sick ? s : (s += ((d.goal_met ? 1 : 0) - s) * STEP)));
  });
  const now = $derived(scores.at(-1) ?? 0);
  $effect(() => { notes.load(); });
  /** Markers on the chart's Days, at their Day's place on the line. */
  const marks = $derived.by(() => {
    const at = new Map(days.map((d, i) => [d.day, i]));
    return notes.markers.flatMap((m) => { const i = at.get(dayOfMoment(m.at)); return i === undefined ? [] : [{ ...m, i }]; });
  });

  // ---- Lapses ----
  /** Settled Days: today only once its goal is met, since it can still be. */
  const settled = $derived(history.at(-1)?.goal_met && !history.at(-1)!.sick ? [...days, history.at(-1)!] : days);
  /** The finished lapses in a list of Days, as first and last Day: missed Days in a row, after a goal Day and ended by one. */
  function lapsesIn(list: DayTotal[]) {
    const out: { from: number; to: number; days: number }[] = [];
    let start = -1, end = -1, missed = 0, seenGoal = false;
    list.forEach((d, i) => {
      if (d.sick) return;
      if (d.goal_met) { if (missed && seenGoal) out.push({ from: start, to: end, days: missed }); missed = 0; seenGoal = true; }
      else { if (!missed) start = i; end = i; missed++; }
    });
    return out;
  }
  type Lapse = ReturnType<typeof lapsesIn>[number];
  const daysOf = (r: Lapse) => r.days;
  const lapses = $derived(lapsesIn(settled).map(daysOf));
  /** The middle length (the upper one of an even count), so it's always a whole number of Days. */
  const middle = (xs: number[]) => { const s = [...xs].sort((a, b) => a - b); return s[Math.floor(s.length / 2)]; };
  const nDays = (n: number) => `${n} ${n === 1 ? "Day" : "Days"}`;
  /** The ones on the chart. */
  const runs = $derived(lapsesIn(days));
  const usualRun = $derived(lapses.length ? middle(lapses) : Infinity);
  /** Whether a lapse on the chart ran longer than the usual one (it gets a band). */
  const isLong = (r: Lapse) => daysOf(r) > usualRun;
  const lapse = $derived.by(() => {
    if (lapses.length < 3) return null;
    if (lapses.length >= 9) {
      const recent = middle(lapses.slice(-6)), earlier = middle(lapses.slice(0, -6));
      if (recent !== earlier) return { usual: nDays(recent), change: `, ${recent < earlier ? "down" : "up"} from ${earlier}`,
        title: `Your last 6 lapses usually lasted ${nDays(recent)}; the ${lapses.length - 6} before them, ${nDays(earlier)}` };
    }
    const usual = middle(lapses);
    return { usual: nDays(usual), change: "", title: `Over ${lapses.length} lapses, a lapse usually lasted ${nDays(usual)}` };
  });

  const W = 600;
  const H = $derived(drawHeight(pw, ph, 170));
  /** Drawing units per screen pixel: chart text is 11px on screen, 11 * k here. */
  const k = $derived(W / (pw || W));
  /** The Markers' flags, above the plot: lower when the lapse label needs its lane over them. */
  const flagY = $derived(lapse ? Math.round(2 + 12 * k) : 3);
  const y1 = $derived(flagY + flagLane(k));
  // Room at the left for the axis's name and "100%", and below for the goal
  // ticks and the months, held in screen pixels so a narrow card doesn't
  // crowd them together.
  const x0 = $derived(Math.round(16 + k * (7 + 6.6 * 4)));
  /** The goal Days' ticks, as one path rather than an element a Day: each a box 1.8 wide and 6 high. */
  const ticks = $derived(days.map((d, i) => (d.goal_met && !d.sick ? `M${(xAt(i) - 0.9).toFixed(3)},${y0 + 4}h1.8v6h-1.8z` : "")).join(""));
  const pct = (v: number) => `${Math.round(v * 100)}%`;
  // And at the right for today's value (bold 9px figures, about 5.6px each).
  const x1 = $derived(W - Math.max(8, Math.round(k * (7 + 5.6 * pct(now).length))));
  const y0 = $derived(H - Math.round(18 + 8 * k));
  const xAt = (i: number) => x0 + (days.length > 1 ? (i / (days.length - 1)) * (x1 - x0) : 0);
  const yAt = (v: number) => y0 - v * (y0 - y1);
  /** A label where each month begins, skipping any that would run into the
   *  one before (three letters and a space): years of history thin them out. */
  const months = $derived.by(() => {
    const kept: { d: DayTotal; i: number }[] = [];
    days.forEach((d, i) => { if (d.day.slice(8) === "01" && i > 2 && (!kept.length || xAt(i) - xAt(kept.at(-1)!.i) >= k * 26.4)) kept.push({ d, i }); });
    return kept;
  });
</script>

<TrendCard title="Habit strength">
  {#if days.length < 2}
    <p class="empty">Two finished Days draw the first line.</p>
  {:else}
  <div class="plot tall" bind:clientWidth={pw} bind:clientHeight={ph}>
  <svg class="chart" viewBox="0 0 {W} {H}" style="--k: {k}" role="img" aria-label="Habit strength over time">
    <ChartAxis ticks={[0, 0.5, 1]} {yAt} {x0} {x1} {y0} {y1} title="Strength" format={(v) => `${v * 100}%`} />
    {#each runs as r (r.from)}
      {@const half = days.length > 1 ? (x1 - x0) / (days.length - 1) / 2 : 0}
      {@const long = isLong(r)}
      <!-- Every lapse as a red bar in the tick lane; a longer one than usual also as a faint band behind the line. -->
      {#if long}<rect x={xAt(r.from) - half} y={y1} width={xAt(r.to) - xAt(r.from) + 2 * half} height={y0 - y1} fill="var(--worse)" opacity=".16" />{/if}
      <rect x={xAt(r.from) - half + 0.6} y={y0 + 5} width={Math.max(1.2, xAt(r.to) - xAt(r.from) + 2 * half - 1.2)} height="4" rx="1" fill="var(--worse)" opacity={long ? 1 : 0.7}><title>A lapse of {nDays(r.days)}</title></rect>
    {/each}
    <MarkerLines marks={marks.map((m) => ({ x: xAt(m.i), text: m.text }))} {y0} y1={flagY} />
    <path d={ticks} fill="var(--voucher)" />
    <path d={scores.map((s, i) => `${i ? "L" : "M"}${xAt(i).toFixed(1)},${yAt(s).toFixed(1)}`).join("")} fill="none" stroke="var(--goal)" stroke-width="2.4" stroke-linejoin="round" />
    {#each months as m}<text x={xAt(m.i)} y={H - 4}>{monthOf(m.d.day)}</text>{/each}
    {#if lapse}<text class="tag lapse" x={W} y={9 * k} text-anchor="end"><title>{lapse.title}</title>Lapses: usually <tspan>{lapse.usual}</tspan>{lapse.change}</text>{/if}
    <text class="tag end" x={x1 + 4 * k} y={yAt(now) + 3.2 * k} style="fill: var(--goal)">{pct(now)}</text>
  </svg>
  </div>
  <!-- A key for each mark in view; it wraps to a second row in a narrow slot, and the plot gives up the height. -->
  <Legend items={[
    { kind: "line", color: "var(--goal)", label: "Habit strength" },
    ...(days.some((d) => d.goal_met && !d.sick) ? [{ kind: "tick" as const, color: "var(--voucher)", label: "Goal Day" }] : []),
    ...(runs.length ? [{ kind: "line" as const, color: "var(--worse)", label: "Lapse" }] : []),
    ...(runs.some(isLong) ? [{ kind: "box" as const, color: "color-mix(in srgb, var(--worse) 16%, transparent)", label: "Long lapse" }] : []),
    ...markerKeys(marks, "markerline"),
  ]} />
  {/if}
  <!-- What the score is can't be drawn, so it keeps one line of definition. -->
  {#snippet foot()}Each goal Day lifts it, each miss dents it; it never resets.{/snippet}
</TrendCard>

<style>
  svg.chart text.lapse { fill: var(--muted); }
  svg.chart text.lapse tspan { fill: var(--ink); font-weight: 700; }
</style>
