<script lang="ts">
  // Is meeting my goal becoming a habit? Loop Habit Tracker's idea: a score
  // that rises with each goal Day and fades slowly with misses, so one missed
  // Day dents it rather than wiping it out the way a streak does. Each Day
  // moves it 1/19th of the way toward 100% (goal met) or 0% (missed), which
  // halves a gap in about 13 Days. Ticks along the bottom mark goal Days.
  // The line ends in today's value, and a faint ring two weeks back carries
  // that Day's, so the comparison reads off the chart. A label at the top
  // right, in a lane of its own over the plot, says how long a lapse (missed
  // Days in a row, ended by a goal Day) usually lasts: the median of every
  // finished lapse, once there are 3. From 9 on it gives the last 6 lapses'
  // median instead, and the earlier ones' beside it ("down from 3") when the
  // two differ, so a miss reads as information. Each finished lapse is drawn
  // too: a red bar in the tick lane where it ran, and for one longer than
  // usual a faint red band behind the line, so the long ones stand out.
  // A legend under the chart keys each mark (only those in view), and the
  // foot line says what the score is, since that can't be drawn.
  import TrendCard from "$core/components/TrendCard.svelte";
  import ChartAxis from "$core/components/ChartAxis.svelte";
  import Legend from "$core/components/Legend.svelte";
  import MarkerLines, { flagLane } from "$core/components/MarkerLines.svelte";
  import { dayOfMoment, markerKeys, notes } from "$core/notes.svelte";
  import { finishedDays } from "$core/insights";
  import { monthOf } from "$core/trends";
  import type { DayTotal } from "$core/types";
  import { drawHeight, fitsSlot } from "$core/fit.svelte";
  const fit = fitsSlot();
  let pw = $state(0), ph = $state(0);

  let { history, firstDay }: { history: DayTotal[]; firstDay: string | undefined } = $props();
  const STEP = 1 - Math.pow(0.5, 1 / 13);
  // Finished Days only; today joins once it's over.
  const days = $derived(finishedDays(history, firstDay));
  const scores = $derived.by(() => {
    let s = 0;
    return days.map((d) => (s += ((d.goal_met ? 1 : 0) - s) * STEP));
  });
  const now = $derived(scores.at(-1) ?? 0);
  $effect(() => { notes.load(); });
  /** Markers on the chart's Days, at their Day's place on the line. */
  const marks = $derived.by(() => {
    const at = new Map(days.map((d, i) => [d.day, i]));
    return notes.markers.flatMap((m) => { const i = at.get(dayOfMoment(m.at)); return i === undefined ? [] : [{ ...m, i }]; });
  });
  const then = $derived(scores.at(-15) ?? 0);

  // ---- Lapses ----
  /** Settled Days: today only once its goal is met, since it can still be. */
  const settled = $derived(history.at(-1)?.goal_met ? [...days, history.at(-1)!] : days);
  /** Lengths of finished lapses: missed Days in a row, ended by a goal Day. */
  const lapses = $derived.by(() => {
    const out: number[] = [];
    let run = 0, seenGoal = false;
    for (const d of settled) {
      if (d.goal_met) { if (run && seenGoal) out.push(run); run = 0; seenGoal = true; }
      else run++;
    }
    return out;
  });
  /** The middle length (the upper one of an even count), so it's always a whole number of Days. */
  const middle = (xs: number[]) => { const s = [...xs].sort((a, b) => a - b); return s[Math.floor(s.length / 2)]; };
  const nDays = (n: number) => `${n} ${n === 1 ? "Day" : "Days"}`;
  /** The finished lapses on the chart, as first and last Day: missed Days in a row, after a goal Day and ended by one. */
  const runs = $derived.by(() => {
    const out: { from: number; to: number }[] = [];
    let start = -1, seenGoal = false;
    days.forEach((d, i) => {
      if (d.goal_met) { if (start >= 0 && seenGoal) out.push({ from: start, to: i - 1 }); start = -1; seenGoal = true; }
      else if (start < 0) start = i;
    });
    return out;
  });
  const usualRun = $derived(lapses.length ? middle(lapses) : Infinity);
  /** Whether a lapse on the chart ran longer than the usual one (it gets a band). */
  const isLong = (r: { from: number; to: number }) => r.to - r.from + 1 > usualRun;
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
  const H = $derived(fit ? drawHeight(pw, ph, 170) : 170);
  /** Drawing units per screen pixel: chart text is 11px on screen, 11 * k here. */
  const k = $derived(W / (pw || W));
  /** The Markers' flags, above the plot: lower when the lapse label needs its lane over them. */
  const flagY = $derived(lapse ? Math.round(2 + 12 * k) : 3);
  const y1 = $derived(flagY + flagLane(k));
  // Room at the left for the axis's name and "100%", and below for the goal
  // ticks and the months, held in screen pixels so a narrow card doesn't
  // crowd them together.
  const x0 = $derived(Math.round(16 + k * (7 + 6.6 * 4)));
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
  /** Two weeks back: a ring on the line, and its value just clear of the
   *  line, above or below, centred on the ring or hanging off either side of
   *  it: whichever spot inside the plot sits closest to the ring. On a narrow
   *  chart that can be well above it, over a peak, so a faint leader then
   *  ties the value to its ring. */
  const back = $derived.by(() => {
    if (scores.length < 15) return null;
    const i = scores.length - 15, x = xAt(i), y = yAt(then), text = `${pct(then)} 2 wk ago`, w = text.length * 5.6 * k;
    const spots = [x - w / 2, x - 2 * k, x + 2 * k - w].map((l) => Math.min(Math.max(l, x0 + 2 * k), x1 - w)).flatMap((l) => {
      const ys = scores.map((v, j) => [xAt(j), yAt(v)]).filter(([xj]) => xj >= l - 4 && xj <= l + w + 4).map(([, yj]) => yj);
      return [Math.min(...ys, y - 3 * k) - 4 * k, Math.max(...ys, y + 3 * k) + 11 * k].map((ly) => ({ l, ly }));
    }).filter((p) => p.ly - 6.7 * k >= y1 - 2 * k && p.ly <= y0 - 1 * k);
    const off = (p: { l: number; ly: number }) => Math.abs(p.ly - 3.2 * k - y) + Math.max(0, p.l - x, x - (p.l + w)) / 2;
    const best = spots.sort((p, q) => off(p) - off(q))[0] ?? { l: Math.min(Math.max(x - w / 2, x0), x1 - w), ly: y - 7 * k };
    const lx = Math.min(Math.max(x, best.l), best.l + w), above = best.ly < y;
    const lead = Math.abs(best.ly - 3.2 * k - y) > 12 * k ? { x: lx, from: y + (above ? -4 : 4) * k, to: best.ly + (above ? 3 : -9) * k } : null;
    return { x, y, lx: best.l, ly: best.ly, text, lead };
  });
</script>

<TrendCard title="Habit strength">
  {#if days.length < 2}
    <p class="empty">Two finished Days draw the first line.</p>
  {:else}
  <div class="plot" bind:clientWidth={pw} bind:clientHeight={ph}>
  <svg class="chart" viewBox="0 0 {W} {H}" style="--k: {k}" role="img" aria-label="Habit strength over time">
    <ChartAxis ticks={[0, 0.5, 1]} {yAt} {x0} {x1} {y0} {y1} title="Strength" format={(v) => `${v * 100}%`} />
    {#each runs as r (r.from)}
      {@const half = days.length > 1 ? (x1 - x0) / (days.length - 1) / 2 : 0}
      {@const long = isLong(r)}
      <!-- Every lapse as a red bar in the tick lane; a longer one than usual also as a faint band behind the line. -->
      {#if long}<rect x={xAt(r.from) - half} y={y1} width={xAt(r.to) - xAt(r.from) + 2 * half} height={y0 - y1} fill="var(--worse)" opacity=".16" />{/if}
      <rect x={xAt(r.from) - half + 0.6} y={y0 + 5} width={Math.max(1.2, xAt(r.to) - xAt(r.from) + 2 * half - 1.2)} height="4" rx="1" fill="var(--worse)" opacity={long ? 1 : 0.7}><title>A lapse of {nDays(r.to - r.from + 1)}</title></rect>
    {/each}
    <MarkerLines marks={marks.map((m) => ({ x: xAt(m.i), text: m.text, rule: m.rule }))} {y0} y1={flagY} />
    {#each days as d, i}{#if d.goal_met}<rect x={xAt(i) - 0.9} y={y0 + 4} width="1.8" height="6" fill="var(--voucher)" />{/if}{/each}
    <path d={scores.map((s, i) => `${i ? "L" : "M"}${xAt(i).toFixed(1)},${yAt(s).toFixed(1)}`).join("")} fill="none" stroke="var(--goal)" stroke-width="2.4" stroke-linejoin="round" />
    {#each months as m}<text x={xAt(m.i)} y={H - 4}>{monthOf(m.d.day)}</text>{/each}
    {#if back}
      {#if back.lead}<line x1={back.lead.x} x2={back.lead.x} y1={back.lead.from} y2={back.lead.to} stroke="var(--goal)" stroke-width={k} opacity=".45" />{/if}
      <circle cx={back.x} cy={back.y} r={3 * k} fill="var(--surface)" stroke="var(--goal)" stroke-width={1.4 * k} opacity=".7" />
      <text class="tag" x={back.lx} y={back.ly} style="fill: var(--goal); opacity: .65">{back.text}</text>
    {/if}
    {#if lapse}<text class="tag lapse" x={W} y={9 * k} text-anchor="end"><title>{lapse.title}</title>Lapses: usually <tspan>{lapse.usual}</tspan>{lapse.change}</text>{/if}
    <text class="tag end" x={x1 + 4 * k} y={yAt(now) + 3.2 * k} style="fill: var(--goal)">{pct(now)}</text>
  </svg>
  </div>
  <!-- A key for each mark in view; it wraps to a second row in a narrow slot, and the plot gives up the height. -->
  <Legend items={[
    { kind: "line", color: "var(--goal)", label: "Habit strength" },
    ...(days.some((d) => d.goal_met) ? [{ kind: "tick" as const, color: "var(--voucher)", label: "Goal Day" }] : []),
    ...(runs.length ? [{ kind: "line" as const, color: "var(--worse)", label: "Lapse" }] : []),
    ...(runs.some(isLong) ? [{ kind: "box" as const, color: "color-mix(in srgb, var(--worse) 16%, transparent)", label: "Long lapse" }] : []),
    ...markerKeys(marks, "markerline"),
  ]} />
  {/if}
  <!-- What the score is can't be drawn, so it keeps one line of definition. -->
  {#snippet foot()}Each goal Day lifts it, each miss dents it; it never resets.{/snippet}
</TrendCard>

<style>
  /* A chart that still reads in a short slot: the line under it gives way first (TrendCard). */
  :global(.card.fit) div.plot { min-height: 90px; }
  /* Values on the chart: a halo in the card's colour keeps them readable
     where they cross a grid line or the line itself. */
  svg.chart text.tag { paint-order: stroke; stroke: var(--surface); stroke-width: calc(3px * var(--k, 1)); stroke-linejoin: round; }
  svg.chart text.end { font-weight: 700; }
  svg.chart text.lapse { fill: var(--muted); }
  svg.chart text.lapse tspan { fill: var(--ink); font-weight: 700; }
</style>
