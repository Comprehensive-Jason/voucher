<script lang="ts">
  // Which habits am I keeping up? A row per switched-on source, a cell filled
  // in its colour on each Day it earned at least one Voucher, and how many
  // Days in a row it's earned up to now; the longest run (every source tied
  // for it) has its name and run in ink, the rest muted. The Days scroll
  // sideways, back as far as the log keeps them, with the month's name where
  // one starts and each Monday's date ("09-14") along the top; it opens at
  // today. The names, the runs, and the dates stay put while the squares
  // scroll under them, sideways and (in a short slot) up and down; the dates
  // sit outside the scroller and follow it sideways, so a fling past the last
  // row stretches only the rows, with Earned's pills counting the rows out of view. The wheel
  // moves the Days, except over the names or the runs, where it moves the
  // rows. Only the Days in view and a few either side are drawn; the grid
  // keeps a column for every Day, so the rest keep their room.
  // It follows the shared Day (that Day's column
  // is outlined and scrolled into view), and tapping a cell shares its Day.
  // A Day with a Marker carries Activity's corner tick on each of its cells
  // (the Marker colour), the texts in their
  // tooltips, with a key under the grid while any is drawn.
  import { wheelScroll } from "$core/wheel";
  import { untrack } from "svelte";
  import TrendCard from "$core/components/TrendCard.svelte";
  import Legend from "$core/components/Legend.svelte";
  import ScrollCue from "$core/components/ScrollCue.svelte";
  import { dayOfMoment, markerKeys, notes } from "$core/notes.svelte";
  import { compareSources, styleOf } from "$core/sources";
  import { MONTHS } from "$core/trends";
  import { shortDate } from "$core/time";
  import { selection } from "$core/selection.svelte";
  import { fitsSlot } from "$core/fit.svelte";
  import { heat } from "$core/heat.svelte";
  import type { DayTotal, Marker, SourceProgress } from "$core/types";
  import { drawnWithFocus, endDrawn, firstDrawn } from "./drawn";
  import { scrollView } from "./scrollview.svelte";
  const fit = fitsSlot();

  let { history, sources }: { history: DayTotal[]; sources: SourceProgress[] } = $props();
  /** Days the log still holds earnings by source for, oldest first (at least four weeks). */
  const days = $derived.by(() => {
    const first = history.findIndex((d) => Object.keys(d.by_source ?? {}).length);
    return history.slice(first < 0 ? -28 : Math.min(first, history.length - 28));
  });
  const today = $derived(history.at(-1)?.day ?? "");
  const chosen = $derived(selection.day ?? today);
  // The switched-on sources, or, without that list, whichever sources earned in these Days.
  const ids = $derived(sources.length ? sources.filter((s) => s.on).map((s) => s.id) : [...new Set(days.flatMap((d) => Object.keys(d.by_source ?? {})))]);
  // A new history usually changes only today: the Days' dates, and each
  // source's row, keep their objects while they read the same, so only a
  // row that changed is drawn again (a cell per Day, a hundred a row).
  let lastDates: string[] = [];
  const dates = $derived.by(() => {
    const next = days.map((d) => d.day);
    return next.length === lastDates.length && next.every((d, i) => d === lastDates[i]) ? lastDates : (lastDates = next);
  });
  type Row = ReturnType<typeof styleOf> & { id: string; hit: boolean[]; run: number };
  let drawn = new Map<string, { text: string; row: Row }>(), lastRows: Row[] = [];
  const rows = $derived.by(() => {
    const next = new Map<string, { text: string; row: Row }>();
    const out = ids
      .map((id) => ({ ...styleOf(id), id }))
      .sort((a, b) => compareSources(a, b))
      .map((s): Row => {
        const hit = days.map((d) => (d.by_source?.[s.id] ?? 0) > 0);
        // Days in a row up to now; today doesn't break it while it's still open.
        let run = 0;
        for (let i = hit.length - 1; i >= 0; i--) { if (hit[i]) run++; else if (i < hit.length - 1) break; }
        const text = `${s.name}|${s.color}|${run}|${dates.length}|${hit.map(Number).join("")}`;
        const old = drawn.get(s.id);
        const row = old && old.text === text && old.row.hit.length === hit.length ? old.row : { ...s, hit, run };
        next.set(s.id, { text, row });
        return row;
      });
    drawn = next;
    return out.length === lastRows.length && out.every((r, i) => r === lastRows[i]) ? lastRows : (lastRows = out);
  });
  // Markers on the Days drawn, by Day, oldest first.
  $effect(() => { notes.load(); });
  const marksOn = $derived.by(() => {
    const have = new Set(dates);
    const out = new Map<string, Marker[]>();
    for (const m of notes.markers) { const d = dayOfMoment(m.at); if (have.has(d)) out.set(d, [...(out.get(d) ?? []), m]); }
    return out;
  });
  const marks = $derived([...marksOn.values()].flat());
  /** A Day's Markers as tooltip lines, after the cell's own line. */
  const markLines = (day: string) => (marksOn.get(day) ?? []).map((m) => `\n${m.text}`).join("");
  /** The longest current run, in Days; 0 when no source is on a run. */
  const longest = $derived(Math.max(0, ...rows.map((r) => r.run)));

  /** The label over a Day's column: the month's name where one starts, each
   *  Monday's date, else nothing. A date runs about two columns wide, so a
   *  Monday just before or after a month's start leaves the month its room. */
  const label = (day: string) => {
    const date = Number(day.slice(8));
    if (date === 1) return MONTHS[Number(day.slice(5, 7)) - 1];
    if (new Date(`${day}T12:00:00Z`).getUTCDay() !== 1) return "";
    const last = new Date(Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)), 0)).getUTCDate();
    return date === 2 || date >= last - 1 ? "" : shortDate(day, today);
  };

  // Squares as big as Activity's, so both grids read the same.
  const CELL = $derived(heat.cell), GAP = $derived(heat.gap);
  let scroller = $state<HTMLDivElement>();
  /** How wide the pinned columns are, so a Day centers between them. */
  let namesW = $state(0), runsW = $state(0);
  /** How far the Days scroll sideways, so the dates over them move as far. */
  let range = $state(0);
  let track = $state<HTMLDivElement>();
  $effect(() => {
    const el = scroller;
    if (!el) return;
    const measure = () => {
      range = Math.max(0, el.scrollWidth - el.clientWidth);
      // Every row's name, and every row's run, is as wide as its column.
      namesW = (el.querySelector(".name") as HTMLElement | null)?.offsetWidth ?? 0;
      runsW = (el.querySelector(".run") as HTMLElement | null)?.offsetWidth ?? 0;
    };
    measure();
    const resized = new ResizeObserver(measure);
    resized.observe(el);
    for (const inner of el.children) resized.observe(inner);
    // Where the browser can't tie the dates to the scroll in CSS, they follow it here.
    if (CSS.supports("animation-timeline: scroll()")) return () => resized.disconnect();
    const follow = () => { if (track) track.style.translate = `${-el.scrollLeft}px 0`; };
    follow();
    el.addEventListener("scroll", follow, { passive: true });
    return () => { resized.disconnect(); el.removeEventListener("scroll", follow); };
  });
  // ---- The Days drawn ----
  /** Spare columns drawn past each edge, so a fast scroll never runs out of them. */
  const OVER = 8;
  const view = scrollView("x");
  /** The Day whose square had the keyboard's focus last. */
  let focused = $state("");
  // The Days show between the pinned columns, so the first in view is as many columns along as the scroll.
  const first = $derived(firstDrawn(view.at, CELL + GAP, dates.length, OVER));
  const end = $derived(endDrawn(view.at + Math.max(0, view.size - namesW - runsW), CELL + GAP, dates.length, OVER));
  /** The columns drawn, by their place among the Days. */
  const cols = $derived(drawnWithFocus(first, end, dates.length, dates.indexOf(focused)));
  /** Scrolls a Day's column to the middle (or the end, for today). */
  function reveal(day: string, smooth: boolean) {
    if (!scroller) return;
    const i = dates.indexOf(day);
    const left = i < 0 || day === today ? scroller.scrollWidth : i * (CELL + GAP) + CELL / 2 - (scroller.clientWidth - namesW - runsW) / 2;
    scroller.scrollTo({ left: Math.max(0, left), behavior: smooth ? "smooth" : "instant" });
    if (!smooth) view.sync();
  }
  // Again when Activity resizes the squares (after this has opened), which moves the end.
  $effect(() => { dates.length; CELL; GAP; if (scroller) untrack(() => reveal(chosen, false)); });
  $effect(() => {
    selection.seq;
    const day = chosen;
    untrack(() => { if (selection.from !== "sourcestreaks") reveal(day, true); });
  });
  /** The dates sit outside the scroller, so the wheel over them is passed on
   *  to it: the Days move, as they do under the wheel over the squares. */
  function wheelDays(node: HTMLElement) {
    const pass = (e: WheelEvent) => {
      if (!scroller || e.ctrlKey) return;
      // Sideways already (a touchpad, or Shift with a mouse wheel): the clip can't scroll, so move the Days here.
      const sideways = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.shiftKey ? e.deltaY : 0;
      if (sideways) { scroller.scrollBy({ left: sideways }); e.preventDefault(); return; }
      const copy = new WheelEvent("wheel", { deltaX: e.deltaX, deltaY: e.deltaY, deltaMode: e.deltaMode, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, cancelable: true });
      if (!scroller.dispatchEvent(copy)) e.preventDefault();
    };
    node.addEventListener("wheel", pass, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", pass) };
  }
  const pick = (day: string) => selection.set("sourcestreaks", { day: day === today ? null : day, picked: true });
</script>

<TrendCard title="Source streaks" date={{ day: selection.day ?? today, today, oldest: dates[0], onpick: (d) => selection.set("sourcestreaks-step", { day: d === today ? null : d, picked: false }) }}>
  <div class="frame" class:fit>
  <!-- Over the names, so the upper pill sits in the empty corner beside the dates, not on them. -->
  <ScrollCue target={scroller} rows=".name" x="52px" />
  <!-- Between the pinned columns, sliding as the Days do. -->
  <div class="dates" aria-hidden="true" use:wheelDays style="--cell: {CELL}px; --gap: {GAP}px">
    <div class="clip" style="left: {namesW}px; right: {runsW}px">
      <div class="track" bind:this={track} style:--range="{range}px">
        {#each dates as day, i (day)}{#if label(day)}<b class:month={day.endsWith("-01")} class:on={day === chosen} style="left: calc({i} * (var(--cell) + var(--gap)))">{label(day)}</b>{/if}{/each}
      </div>
    </div>
  </div>
  <div class="grid noscrollbar" class:fit bind:this={scroller} use:wheelScroll use:view.follow onfocusin={(e) => { focused = (e.target as HTMLElement).dataset.day ?? focused; }} style="--cell: {CELL}px; --gap: {GAP}px; --row: {Math.max(CELL, 14)}px">
    <div class="table" style="grid-template-columns: var(--names) repeat({dates.length}, var(--cell)) minmax(max-content, 1fr)">
      {#each rows as r, ri (r.id)}
        <span class="name ellip" style="grid-area: {ri + 1} / 1" data-wheel="updown" class:top={ri === 0} class:best={longest > 0 && r.run === longest}>{r.name}</span>
        {#each cols as i (dates[i])}
          {@const on = r.hit[i]}
          <button class="cell pressdim" class:day-picked={dates[i] === chosen} class:marker-corner={marksOn.has(dates[i])} data-day={dates[i]} style="grid-area: {ri + 1} / {i + 2}{on ? `; background: ${r.color}` : ""}" title="{shortDate(dates[i], today)}: {r.name} {on ? 'earned' : 'did not earn'}{markLines(dates[i])}" aria-label="{dates[i]}, {r.name}" onclick={() => pick(dates[i])}></button>
        {/each}
        <span class="run" style="grid-area: {ri + 1} / {dates.length + 2}" data-wheel="updown" class:top={ri === 0} class:best={longest > 0 && r.run === longest}>{r.run ? `${r.run} ${r.run === 1 ? "Day" : "Days"}` : "–"}</span>
      {/each}
    </div>
  </div>
  </div>
  {#if marks.length}<Legend items={markerKeys(marks, "corner")} />{/if}
</TrendCard>

<style>
  /* One scroller, sideways, and up and down too when the rows fill a short
     slot (tablet or PC); the names, the runs, and the dates are pinned to its
     edges. */
  /* Room under it, with the gap, for the lower pill hanging over its edge (ScrollCue). */
  .frame { position: relative; display: flex; flex-direction: column; margin-bottom: 6px; timeline-scope: --days; }
  .frame.fit { flex: 1; min-height: 0; }
  /* Positioned, so the pills measure the rows from its top. */
  .grid { position: relative; overflow-x: auto; overscroll-behavior-x: contain; }
  .grid.fit { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  /* A row is a square tall, or a line of names tall when Activity's squares
     are smaller than that, so the names never overlap. As wide as its Days
     and pinned columns, or the card, so the runs sit at its right edge.
     Room below for the last row's outline. */
  .table {
    --names: calc(108px - var(--gap));
    display: grid; grid-auto-rows: var(--row); gap: var(--gap);
    width: max-content; min-width: 100%; padding: 4px 0;
  }
  /* Pinned, on the card's colour so the squares pass under them; each
     reaches over the gap beside it but leaves 4px of it, room for the
     shared Day's outline, as the strip's own padding did. */
  .name, .run { position: sticky; z-index: 1; background: var(--surface); }
  /* The names and runs cover the gap under them too, so no square shows between two names. */
  .name, .run { margin-bottom: calc(-1 * var(--gap)); }
  /* And a little past their edges, so a square or the shared Day's ring
     passing under them never shows at a hairline seam (between two runs,
     or a name and the card's edge) or above the first row. Only the first
     row reaches up, since a later row's reach would paint over the text
     of the row above. */
  .name { --reach: -4px; }
  .run { --reach: 4px; }
  .name, .run { box-shadow: var(--reach) 0 var(--surface), 0 4px var(--surface); }
  .name.top, .run.top { box-shadow: var(--reach) 0 var(--surface), 0 4px var(--surface), 0 -4px var(--surface), var(--reach) -4px var(--surface); }
  .name { left: 0; margin-right: calc(4px - var(--gap)); padding-right: 8px; }
  .run { right: 0; margin-left: calc(4px - var(--gap)); padding: 0 0 0 8px; min-width: 42px; }
  /* The dates' line, outside the scroller: a window between the pinned
     columns, and in it the dates, each over its Day's column (a date runs
     past its own column). The window starts 4px short of the first column,
     as the names leave 4px of the gap. */
  .dates { position: relative; flex: none; height: 14px; margin-top: 4px; }
  .clip { position: absolute; top: 0; bottom: 0; overflow: hidden; }
  .track { position: absolute; inset: 0 auto 0 4px; }
  .track b { position: absolute; bottom: 1px; font: 500 var(--axis-size) var(--mono); color: var(--faint); white-space: nowrap; }
  .track b.month { color: var(--muted); font-weight: 700; }
  .track b.on { color: var(--ink); }
  /* The dates move as far as the Days have scrolled, in step with the
     scroll itself rather than a frame behind it. */
  .grid { scroll-timeline: --days x; }
  @supports (animation-timeline: scroll()) {
    /* ui-lint-allow motion: tied to the scroll, not to time, so it must move exactly as far as the Days do. */
    .track { animation: slide-days auto linear both; animation-timeline: --days; }
  }
  @keyframes slide-days { to { translate: calc(-1 * var(--range)) 0; } }
  .name { font-size: 13.5px; line-height: var(--row); color: var(--muted); }
  .run { font: 500 12px/var(--row) var(--mono); color: var(--muted); text-align: right; white-space: nowrap; }
  /* The longest run going: name and run in ink. */
  .name.best { color: var(--ink); font-weight: 600; }
  .run.best { color: var(--ink); font-weight: 700; }
  .cell { --corner-size: min(8px, var(--cell)); position: relative; display: block; align-self: center; width: var(--cell); height: var(--cell); padding: 0; border: 0; border-radius: 4px; background: var(--well); cursor: pointer; }
  /* Keyboard focus shows over it, as on Activity. */
  .cell:focus-visible { outline-color: var(--voucher); }
</style>
