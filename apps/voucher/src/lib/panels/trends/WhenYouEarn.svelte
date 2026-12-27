<script lang="ts">
  // What are my productive hours? A row per Day (or the average Day of each
  // week or month), a cell per hour from 06:00, brighter for more Vouchers.
  // Newest at the bottom; scroll up for earlier ones, as far as the log
  // keeps them. The busiest hour's column is outlined, with its time and
  // "busiest over N Days" over it (every finished Day the log keeps hours for). Today
  // is still going, so it has its own row but joins the averages and the busiest
  // hour once it's over (unless it's the only Day). The hours sit under the rows, outside the scroller,
  // so they never move. Only the rows in view and a few either side are
  // drawn; the rest keep their room. A row holding a Marker has a small notched flag after
  // its date, the texts in its tooltip.
  import TrendCard from "$core/components/TrendCard.svelte";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import HourAxis from "$core/components/HourAxis.svelte";
  import Legend from "$core/components/Legend.svelte";
  import MarkerFlag from "$core/components/MarkerFlag.svelte";
  import { monthOf, mondayOf } from "$core/trends";
  import { zoomFade } from "$core/motion";
  import { inCurfew } from "$core/curfew.svelte";
  import { selection } from "$core/selection.svelte";
  import { untrack } from "svelte";
  import type { DayTotal, Marker } from "$core/types";
  import { dayOfMoment, markerKeys, notes } from "$core/notes.svelte";
  import { fitsSlot } from "$core/fit.svelte";
  import { shortDate } from "$core/time";
  import { endDrawn, firstDrawn } from "./drawn";
  import { scrollView } from "./scrollview.svelte";
  const fit = fitsSlot();

  let { history }: { history: DayTotal[] } = $props();
  type By = "day" | "week" | "month";
  // Opened again, on the span the cards share (even when this card picked it).
  let by = $state<By>(selection.span);
  /** Whether the last switch went to a longer span (Day to Week to Month), for the zoom's direction. */
  let widened = $state(true);
  const LEVELS: By[] = ["day", "week", "month"];
  function setBy(next: By) { widened = LEVELS.indexOf(next) > LEVELS.indexOf(by); by = next; }
  /** A switch made here, which the other cards follow. */
  function pickBy(next: By) { setBy(next); selection.set("when", { span: next, picked: false }); }
  // Day, Week, or Month as the other cards are, and the row holding their Day outlined and in view.
  $effect(() => {
    selection.seq;
    untrack(() => { if (selection.from !== "when" && selection.span !== by) setBy(selection.span); });
  });
  const lastDay = $derived(history.at(-1)?.day ?? "");
  const chosenKey = $derived.by(() => {
    const d = selection.day ?? lastDay;
    // No Day yet (the history still on its way): nothing to group.
    if (!d) return "";
    return by === "day" ? d : by === "week" ? mondayOf(d) : d.slice(0, 7);
  });
  /** Scrolls the picked Day's row into view. */
  function aim(behavior: ScrollBehavior) {
    // A Day with no row (today, before anything is earned) goes to the last
    // one before it, or to the first if it's older than them all.
    const i = Math.max(0, rows.findLastIndex((r) => r.key <= chosenKey));
    // Only the rows scroll (scrollIntoView would move the tablet's strip of cards too).
    if (scroller && rows.length) scroller.scrollTo({ top: i * PITCH - scroller.clientHeight + ROW * 2, behavior });
  }
  /** Whether the rows were scrolled by hand since the last aim at a pick. */
  let byHand = false;
  $effect(() => {
    chosenKey;
    rowCount;
    by;
    untrack(() => { byHand = false; aim("smooth"); });
  });
  // Again when the list's height changes, as it does while the card first lays
  // out: a scroll to the newest row stops at the end the list had when it
  // began, a little short of the new one. At once, since a second smooth
  // scroll on top of the first can leave Chrome doing neither. Rows scrolled
  // by hand stay put.
  $effect(() => {
    view.size;
    untrack(() => { if (!byHand) { aim("instant"); view.sync(); } });
  });
  $effect(() => {
    const el = scroller;
    if (!el) return;
    const moved = () => { byHand = true; };
    for (const e of ["wheel", "touchmove", "keydown"]) el.addEventListener(e, moved, { passive: true });
    return () => { for (const e of ["wheel", "touchmove", "keydown"]) el.removeEventListener(e, moved); };
  });

  // The whole Day, 06:00 to 06:00, with Curfew's hours in the night colour.
  const FIRST = 6, COLS = 24;
  const hourOf = (c: number) => (FIRST + c) % 24;
  const cols = (hours: number[]) => {
    const out = Array<number>(COLS).fill(0);
    hours.forEach((n, h) => (out[(h - FIRST + 24) % 24] += n));
    return out;
  };
  // Only Days whose hours the log still holds.
  const kept = $derived(history.filter((d) => d.hours && d.hours.length));
  /** The Days to average: today, still going, only when it's the only one. */
  const settled = (list: DayTotal[]) => (list.length > 1 ? list.filter((d) => d.day !== lastDay) : list);
  const counted = $derived(settled(kept));
  // Markers by Day, oldest first.
  $effect(() => { notes.load(); });
  const marksOn = $derived.by(() => {
    const out = new Map<string, Marker[]>();
    for (const m of notes.markers) { const d = dayOfMoment(m.at); out.set(d, [...(out.get(d) ?? []), m]); }
    return out;
  });
  type Row = { key: string; label: string; cells: number[]; marks: Marker[] };
  /** Each row as last drawn, with what it shows as text. A new history
   *  usually changes only today's numbers: a row that reads the same keeps
   *  its object, so only the rows that changed are drawn again, and when none
   *  did, the list itself stays and nothing after it is worked out again. */
  let drawn = new Map<string, { text: string; row: Row }>(), lastRows: Row[] = [];
  function keep(list: Row[]): Row[] {
    const next = new Map<string, { text: string; row: Row }>();
    const out = list.map((r) => {
      const text = `${r.label}|${r.cells.join(",")}|${r.marks.map((m) => `${m.at} ${m.text}`).join("|")}`;
      const old = drawn.get(r.key);
      const row = old && old.text === text ? old.row : r;
      next.set(r.key, { text, row });
      return row;
    });
    drawn = next;
    if (out.length === lastRows.length && out.every((r, i) => r === lastRows[i])) return lastRows;
    return (lastRows = out);
  }
  const rows = $derived(keep(rowsOf()));
  // ---- The rows drawn ----
  /** A row's height, and from one row's top to the next's The styles below use the same. */
  const ROW = 14, SPACE = 3, PITCH = ROW + SPACE;
  /** Spare rows drawn past each edge, so a fast scroll never runs out of them. */
  const OVER = 10;
  const view = scrollView("y");
  const first = $derived(firstDrawn(view.at, PITCH, rows.length, OVER));
  const end = $derived(endDrawn(view.at + view.size, PITCH, rows.length, OVER));
  const drawnRows = $derived(rows.slice(first, end));
  /** How many rows there are: the scroll to the shared Day's row (above) follows their number, not each new history. */
  const rowCount = $derived(rows.length);
  function rowsOf(): Row[] {
    if (by === "day") return kept.map((d) => ({ key: d.day, label: shortDate(d.day, lastDay), cells: cols(d.hours!), marks: marksOn.get(d.day) ?? [] }));
    const groups = new Map<string, DayTotal[]>();
    for (const d of kept) {
      const key = by === "week" ? mondayOf(d.day) : d.day.slice(0, 7);
      groups.set(key, [...(groups.get(key) ?? []), d]);
    }
    return [...groups.entries()].map(([key, list]) => {
      const hours = settled(list).map((d) => cols(d.hours!));
      return {
        key, label: by === "week" ? shortDate(key, lastDay) : `${monthOf(key + "-01")}${key.slice(0, 4) === lastDay.slice(0, 4) ? "" : ` ${key.slice(0, 4)}`}`,
        cells: Array.from({ length: COLS }, (_, c) => hours.reduce((a, r) => a + r[c], 0) / hours.length),
        marks: list.flatMap((d) => marksOn.get(d.day) ?? []),
      };
    });
  }
  const marks = $derived(rows.flatMap((r) => r.marks));
  /** A row's flag tooltip: its Markers' texts, each after its Day's date in a week or month. */
  const flagTip = (ms: Marker[]) => ms.map((m) => (by === "day" ? m.text : `${shortDate(dayOfMoment(m.at), lastDay)}: ${m.text}`)).join("\n");
  /** The label column: room for "09-18", or for a date or month with its year ("2025-09-18", "Sep 2025"),
   *  and for a Marker's flag after a long one. */
  const lead = $derived(rows.some((r) => r.label.length > 6) ? (marks.length ? 70 : 58) : 44);
  const max = $derived(Math.max(1e-9, ...rows.flatMap((r) => r.cells)));
  // The heat scale every grid uses: an empty square, then three steps up to the main green.
  const SHADES = ["var(--well)", "var(--heat-1)", "var(--heat-2)", "var(--heat-3)"];
  /** An empty hour during Curfew: the empty square, tinted as every chart tints Curfew. */
  const NIGHT = "var(--night-cell)";
  const shade = (v: number) => (v <= 0 ? SHADES[0] : SHADES[Math.min(3, 1 + Math.floor((v / max) * 2.999))]);

  // Opens on the row holding the shared Day (today's, at first), and goes back to it after a switch.
  let scroller = $state<HTMLDivElement>();

  /** The column of the busiest hour across every finished Day the log keeps hours for
   *  (not only the rows in view), or null with nothing earned. Summed by Day,
   *  not by row: a week or month two Days old counts for its two Days, not as
   *  much as a whole one, and the hour is the same on Day, Week, and Month. */
  const busiest = $derived.by(() => {
    const sums = Array<number>(COLS).fill(0);
    for (const d of counted) cols(d.hours!).forEach((n, c) => (sums[c] += n));
    const top = Math.max(...sums);
    return top > 0 ? sums.indexOf(top) : null;
  });
  // Its label reads away from the column, toward the open side, so it never runs off the card;
  // the time sits next to the column either way.
  // Grid lines: line 1 starts the label column, line c + 2 starts hour column c.
  const peakSpan = $derived(busiest === null ? "" : busiest < COLS / 2 ? `${busiest + 3} / -1` : `2 / ${busiest + 2}`);
</script>

<TrendCard title="When you earn" date={{ day: selection.day ?? lastDay, today: lastDay, oldest: history[0]?.day, unit: by, onpick: (d) => selection.set("when", { day: d === lastDay ? null : d, picked: false }) }}>
  {#snippet tools()}
    <ZoomSwitch options={[{ id: "day", label: "Day" }, { id: "week", label: "Week" }, { id: "month", label: "Month" }]} value={by} onchange={(v) => pickBy(v as By)} />
  {/snippet}
  {#if !rows.length}
    <p class="empty">Vouchers earned by the hour show here as the log fills.</p>
  {:else}
    <!-- Each switch zooms in like the bar graph's Day, Week, and Month. -->
    {#key by}
    <div class="grid" class:fit style="--lead: {lead}px" in:zoomFade={{ out: widened }}>
      <div class="stage">
        <!-- The busiest hour: a label beside its column, on the same columns as the rows. -->
        {#if busiest !== null}
          {@const time = `${String(hourOf(busiest)).padStart(2, "0")}:00`}
          {@const over = `over ${counted.length} ${counted.length === 1 ? "Day" : "Days"}`}
          <div class="cols peak" aria-hidden="true"><span style="grid-column: {peakSpan}" class:end={busiest >= COLS / 2}>{#if busiest >= COLS / 2}busiest {over} <b>{time}</b>{:else}<b>{time}</b> busiest {over}{/if}</span></div>
        {/if}
        <div class="rows scrolly" bind:this={scroller} use:view.follow>
          <div class="all" style="height: {rows.length * PITCH - SPACE}px; padding-top: {first * PITCH}px">
          {#each drawnRows as r (r.key)}
            <div class="row" class:chosen={r.key === chosenKey}><span class="label">{r.label}{#if r.marks.length}{@const color = "var(--marker)"}<svg class="flag" width="9" height="11" viewBox="0 0 10 12" role="img" aria-label="Markers: {flagTip(r.marks)}"><title>{flagTip(r.marks)}</title><MarkerFlag x={1.6} y={1} {color} /></svg>{/if}</span>{#each r.cells as v, c}<i style="background: {v <= 0 && inCurfew(hourOf(c)) ? NIGHT : shade(v)}" title="{v.toFixed(by === 'day' ? 0 : 1)}"></i>{/each}</div>
          {/each}
          </div>
        </div>
        <!-- Over the scroller, not in it, so the outline stays put while the rows scroll. -->
        {#if busiest !== null}
          <div class="cols outline" aria-hidden="true"><i style="grid-column: {busiest + 2}"></i></div>
        {/if}
      </div>
      <!-- Under the rows and outside the scroller, so the hours never move.
           The label column plus HourAxis's own 2px gap meets the cells. -->
      <HourAxis {lead} />
    </div>
    {/key}
    <Legend scale={{ from: "Fewer", colors: SHADES, to: `More Vouchers${by === "day" ? "" : ", per Day on average"}` }} items={markerKeys(marks)} />
  {/if}
</TrendCard>

<style>
  .grid { display: flex; flex-direction: column; gap: 4px; }
  .stage { position: relative; display: flex; flex-direction: column; gap: 3px; }
  /* The rows' columns, for the busiest hour's label and outline. */
  .cols { display: grid; grid-template-columns: var(--lead) repeat(24, minmax(0, 1fr)); column-gap: 2px; pointer-events: none; }
  .peak { height: 12px; }
  .peak span { min-width: 0; padding: 0 2px; font: 500 var(--axis-size)/12px var(--mono); color: var(--muted); white-space: nowrap; }
  .peak span.end { text-align: right; }
  .peak b { color: var(--ink); font-weight: 700; }
  /* From the label's row down to the bottom of the rows in view. */
  .outline { position: absolute; inset: 0; }
  .outline i { margin: 0 -1px; border: 1px solid var(--hatch-key); border-radius: 4px; }
  .row { flex: none; height: 14px; display: grid; grid-template-columns: var(--lead) repeat(24, minmax(0, 1fr)); gap: 2px; align-items: center; }
  /* In a slot the rows scroll in whatever height is left. Too few to fill it,
     they keep their own, so the outline and the hours stop at the last one. */
  .grid.fit { flex: 1; min-height: 0; }
  .grid.fit .stage, .grid.fit .rows { flex: 0 1 auto; min-height: 0; max-height: none; }
  /* Room past the squares for the picked row's 1px outline, which the
     scroller would cut off (a second px below, where the scroll's end can
     round short); the margin takes it back, so nothing moves. */
  .rows { max-height: 263px; margin: -1px -1px -2px 0; padding: 1px 1px 2px 0; }
  /* As tall as every row together, whichever are drawn: padding stands in
     for the ones before them. It changes as rows come and go, which mustn't
     nudge the scroll. */
  .all { box-sizing: border-box; display: flex; flex-direction: column; gap: 3px; overflow-anchor: none; }
  .row i { display: block; height: 14px; border-radius: 3px; }
  .label { display: flex; align-items: center; gap: 3px; min-width: 0; font: 500 var(--axis-size) var(--mono); color: var(--faint); white-space: nowrap; }
  .label .flag { flex: none; }
  /* The row holding the Day picked on any card. */
  .row.chosen .label { color: var(--ink); font-weight: 700; }
  /* The second, unseen px is for scaled screens (Windows at 125%): once the pick
     moves on, Chrome repaints only as far as the shadow reached, and a 1px one
     left a faint line above and below the row. */
  .row.chosen i { box-shadow: 0 0 0 1px var(--hatch-key), 0 0 0 2px transparent; }
</style>
