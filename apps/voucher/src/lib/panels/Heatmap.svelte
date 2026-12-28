<script lang="ts">
  // Days as a grid, a column per week from Monday, as many weeks as fit.
  // Greens grow with what was earned; a Day that met the goal turns gold (the
  // goal's colour everywhere), so a run of met goals stands out. Swipe back
  // through earlier weeks as far as the Ledger's first Day; Days before it and
  // Days to come stay blank. Zoomed out to Year, the last 53 weeks squeeze
  // into the same width; the rows never change height, so zooming only
  // squishes the grid sideways. A sick Day is a plus on an empty square, in
  // both views: in Year its crossbar fills the narrow column.
  import { heat } from "$core/heat.svelte";
  import type { DayTotal } from "$core/types";
  import { untrack } from "svelte";
  import { devicePixelRatio } from "svelte/reactivity/window";
  import TrendCard from "$core/components/TrendCard.svelte";
  import Legend from "$core/components/Legend.svelte";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import { shiftDay, shortDate } from "$core/time";
  import { mondayOf, monthOf } from "$core/trends";
  import { easeOut, ms } from "$core/motion";
  import { wheelScroll } from "$core/wheel";
  import { markerKeys, markersBeside, notes } from "$core/notes.svelte";
  let graphHeight = $state(0);

  let { history, goal, firstDay, selected, onpick }: {
    history: DayTotal[]; goal: number;
    /** The Ledger's first Day; Days before it are blank, not "nothing earned". */
    firstDay?: string;
    /** The Day the hour chart shows, outlined here. */
    selected?: string;
    /** Tapping a Day asks the hour chart to show it. */
    onpick?: (day: string) => void;
  } = $props();

  const WEEKDAYS = ["Mon", "", "Wed", "", "Fri", "", ""];
  const levelOf = (d: DayTotal) => (d.goal_met ? 4 : d.earned === 0 ? 0 : Math.min(3, 1 + Math.floor((d.earned / goal) * 3)));
  const byDay = $derived(new Map(history.map((d) => [d.day, d])));
  const lastDay = $derived(history.at(-1)?.day);
  type Cell = { day: string; level: number; blank: boolean; sick: boolean };
  type Week = { month: string; days: Cell[] };

  // ---- Sizes ----
  // Both views share the rows; only the columns differ.
  let width = $state(0); // the grid's width, right of the weekday labels
  const GAP = 4, YGAP = 2, PAD = 3, YEAR_WEEKS = 53;
  const fromWidth = $derived(width ? Math.max(14, Math.floor((width - 50) / 12 - 12 / 7)) : 20);
  // No taller than the card's height allows: the month row (14) and the
  // outline room (6), then 7 rows of a square and the gap above it. Squares
  // stop shrinking at 8px while the gaps can still give way.
  const row = $derived(graphHeight ? Math.floor((graphHeight - 20) / 7) : Infinity);
  const gap = $derived(Math.max(1, Math.min(GAP, row - 8)));
  const cell = $derived(Math.max(1, Math.min(fromWidth, row - gap)));
  const pitch = $derived(cell + gap);
  // Other day grids draw their squares this size too.
  $effect(() => { if (width) { heat.cell = cell; heat.gap = gap; } });
  /** Weeks that fit across at once. */
  const fit = $derived(Math.max(1, Math.floor((width - 2 * PAD + gap) / pitch)));
  // A Year column and the gap beside it are whole device pixels, or some columns
  // would be drawn a pixel wider than others, which shows on a laptop, where they
  // are only 4 or 5 wide. The pixels left over go on the left.
  const dpr = $derived(devicePixelRatio.current ?? 1);
  const yearGap = $derived(Math.max(1, Math.floor(YGAP * dpr)) / dpr);
  const yearPitch = $derived(Math.floor(((width - 2 * PAD + yearGap) * dpr) / YEAR_WEEKS) / dpr);
  const yearCell = $derived(Math.max(1 / dpr, yearPitch - yearGap));

  /** A Marker's corner tick and its gap on a square this size, no bigger than
   *  `size` and `gap`, and always clear of a goal Day's center dot: together
   *  they reach (across plus down from the corner) short of the dot's edge. */
  const DOT = 0.38, CLEAR = 0.06; // shares of the square's narrow side: --goal-mark's dot, and the gold left beside it
  function tick(w: number, h: number, size: number, gap: number) {
    const reach = Math.max(2, (w + h) / 2 - ((Math.SQRT2 * DOT) / 2 + CLEAR) * Math.min(w, h));
    const g = Math.min(gap, Math.max(reach / 4, reach - size));
    return `--tick: ${Math.min(size, reach - g)}px; --tick-gap: ${g}px`;
  }

  /** The plus in a Year column, in whole device pixels so it isn't lopsided:
   *  a crossbar as wide as the column, and an upright whose width leaves the
   *  same room either side. Centered, or lower and shorter under a Marker's cap,
   *  which is shallower there, and the crossbar thinner, to leave it room. */
  const CAP = 4, SICK_CAP = 1, CAP_GAP = 2.2;
  const yearPlus = $derived.by(() => {
    const snap = (v: number) => Math.max(1, Math.round(v * dpr));
    const wide = snap(yearCell), tall = snap(cell), bar = Math.min(snap(2.8), tall), thin = Math.min(snap(2.2), tall);
    let up = Math.max(1, Math.round(wide * 0.3));
    if ((wide - up) % 2) up = up + 1 < wide ? up + 1 : Math.max(1, up - 1);
    const px = (n: number) => `${n / dpr}px`;
    /** An upright this long, centered on the crossbar at `barTop`. */
    const place = (arm: number, barTop: number, thick: number) => ({ h: px(thick + 2 * arm), y: px(barTop - arm), bar: px(barTop) });
    const middle = Math.max(0, Math.round((tall - bar) / 2));
    const plain = place(Math.min(middle, snap(4.1)), middle, bar);
    // Under a cap, the crossbar starts below the gap's deepest side, and the
    // upright below where the gap crosses the column's middle.
    const under = Math.min(Math.ceil((yearCell + SICK_CAP + CAP_GAP) * dpr), tall - thin);
    const capped = place(Math.max(0, Math.min(tall - thin - under, Math.floor((yearCell / 2) * dpr))), under, thin);
    return `${tick(yearCell, cell, yearCell + CAP, CAP_GAP)}; --sick-cap: ${SICK_CAP}px; --cap-gap: ${CAP_GAP}px; --plus-bar-w: 100%; --plus-bar-h: ${px(bar)}; --bar-cap: ${px(thin)}; --plus-up-w: ${px(up)}; --up: ${plain.h}; --up-y: ${plain.y}; --bar-y: ${plain.bar}; --up-cap: ${capped.h}; --up-cap-y: ${capped.y}; --bar-cap-y: ${capped.bar}`;
  });

  /** Weeks from Monday, oldest first, ending with this week; `count` weeks at least. */
  function weeksBack(count: number): Week[] {
    const last = lastDay;
    if (!last) return [];
    const monday = mondayOf(last);
    const oldest = history[0]?.day ?? last;
    const have = Math.floor((Date.parse(`${monday}T12:00:00Z`) - Date.parse(`${oldest}T12:00:00Z`)) / (7 * 86_400_000)) + 1;
    const n = Math.max(count, have);
    const start = shiftDay(monday, -(n - 1) * 7);
    return Array.from({ length: n }, (_, w) => {
      const days = Array.from({ length: 7 }, (_, i) => {
        const day = shiftDay(start, w * 7 + i), t = byDay.get(day);
        return { day, level: t ? levelOf(t) : 0, sick: !!t?.sick, blank: !t || (!!firstDay && day < firstDay) || day > last };
      });
      // A month's name heads the week its first Day falls in.
      const first = days.find((d) => d.day.slice(8) === "01");
      return { month: first ? monthOf(first.day) : "", days };
    });
  }
  const weeks = $derived(weeksBack(fit));

  // Open on the latest weeks, and stay there as weeks are added, unless scrolled back.
  let scroller = $state<HTMLDivElement>();
  let atEnd = $state(true);
  $effect(() => {
    weeks.length;
    if (scroller && untrack(() => atEnd)) scroller.scrollLeft = scroller.scrollWidth;
  });
  function onScroll() {
    if (!scroller) return;
    atEnd = scroller.scrollLeft + scroller.clientWidth >= scroller.scrollWidth - 2;
  }

  // ---- Zoom ----
  let zoom = $state<"weeks" | "year">("weeks");
  function setZoom(z: "weeks" | "year") {
    if (z === zoom) return;
    atEnd = true; // the weeks reopen on the latest weeks
    zoom = z;
  }
  /** Squeezes sideways toward the right edge, where this week is: the weeks
   *  to the year's column width, or the year out from it. The rows never move. */
  function squish(node: Element, { year: isYear }: { year: boolean }) {
    const ratio = pitch / (yearCell + yearGap); // how much wider a week is than a year's column
    const from = isYear ? ratio : 1 / ratio;
    return { duration: ms("move"), easing: easeOut,
      tick: (t: number) => (node as HTMLElement).style.setProperty("--zoom-t", String(t)),
      css: (t: number) => `transform: scaleX(${from + (1 - from) * t}); opacity: ${t}` };
  }

  // "Today": back to the latest weeks, with today picked.
  const awayFromToday = $derived((zoom === "weeks" && !atEnd) || (!!selected && !!lastDay && selected !== lastDay));
  function backToToday() {
    scroller?.scrollTo({ left: scroller.scrollWidth, behavior: "smooth" });
    if (lastDay) onpick?.(lastDay);
  }
  // Days with a Marker get a small corner tick, and the Marker's text in the
  // tooltip: in the Marker colour.
  $effect(() => { notes.load(); });
  /** A Day's tooltip: its date, then its Markers. */
  const tip = (c: Cell) => (lastDay ? shortDate(c.day, lastDay) : c.day) + (c.sick ? "\nSick Day" : "") + marksOn(c).map((m) => `\n${m.text}`).join("");
  /** A Day's Markers, less a sick Day's own "Sick": the plus already says it. */
  const marksOn = (c: Cell) => markersBeside(c.day, c.sick);
  const label = (c: Cell) => `Show ${c.day} by hour${c.sick ? ", a sick Day" : ""}`;
  /** Sick Days in the last 3 months, for the key, once there are any. */
  const SICK_DAYS = 91;
  const sickKeys = $derived.by(() => {
    if (!lastDay || !history.some((d) => d.sick)) return [];
    const from = shiftDay(lastDay, -(SICK_DAYS - 1));
    return [{ kind: "plus" as const, label: `Sick, ${history.filter((d) => d.sick && d.day >= from).length} in 3 months` }];
  });
  /** The heat greens, fewer to more, for the cells (h0 to h3) and the legend. */
  const HEAT = ["var(--well)", "var(--heat-1)", "var(--heat-2)", "var(--heat-3)"];
</script>

<TrendCard title="Activity" today={{ show: awayFromToday, onclick: backToToday }}>
  {#snippet tools()}
    <ZoomSwitch options={[{ id: "weeks", label: `${fit} weeks` }, { id: "year", label: "Year" }]} value={zoom} onchange={(z) => setZoom(z as "weeks" | "year")} />
  {/snippet}
  <div class="graph" style="--cell: {cell}px; --gap: {gap}px; --ycell: {yearCell}px; --ygap: {yearGap}px" bind:clientHeight={graphHeight}>
    <!-- Shared by both views and outside the scroller, so they never move or bounce. -->
    <div class="labels" aria-hidden="true">
      <span></span>
      {#each WEEKDAYS as w}<span class="weekday">{w}</span>{/each}
    </div>
    <!-- The two views overlap while one squeezes into the other. -->
    <div class="stack" bind:clientWidth={width}>
      {#if zoom === "year"}
        <!-- Worked out in here, so the year costs nothing until it's shown, and stays whole while it squeezes away. -->
        {@const year = weeksBack(YEAR_WEEKS).slice(-YEAR_WEEKS)}
        <div class="heat yheat" style={yearPlus} transition:squish={{ year: true }}>
          {#each year as week (week.days[0].day)}
            <span class="month">{week.month}</span>
            {#each week.days as c (c.day)}
              {#if c.blank}<div class="h blank"></div>
              {:else}<button class="h h{c.level} pressdim" class:day-picked={c.day === selected} class:sick-plus={c.sick} class:marker-corner={marksOn(c).length > 0} title={tip(c)} aria-label={label(c)} onclick={() => onpick?.(c.day)}></button>{/if}
            {/each}
          {/each}
        </div>
      {:else}
        <div class="scroller noscrollbar" bind:this={scroller} use:wheelScroll onscroll={onScroll} transition:squish={{ year: false }}>
          <div class="heat" style={tick(cell, cell, 7, 3)}>
            {#each weeks as week (week.days[0].day)}
              <span class="month">{week.month}</span>
              {#each week.days as c (c.day)}
                {#if c.blank}<div class="h blank"></div>
                {:else}<button class="h h{c.level} pressdim" class:day-picked={c.day === selected} class:sick-plus={c.sick} class:marker-corner={marksOn(c).length > 0} title={tip(c)} aria-label={label(c)} onclick={() => onpick?.(c.day)}></button>{/if}
              {/each}
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </div>
  <Legend scale={{ from: "Fewer", colors: HEAT, to: "More" }} items={[
    { kind: "box", color: "var(--goal-mark)", label: `Goal met, ${goal}+` },
    ...markerKeys(notes.markers, "corner"),
    ...sickKeys,
  ]} />
</TrendCard>

<style>
  /* Weekday labels beside the grid; the rows (--cell tall, set from the
     card's width in the script) are the same in both views. */
  /* The grid takes the spare height and sizes its squares to it. */
  .graph { flex: 1; min-height: 0; overflow: hidden; display: flex; gap: 4px; }
  .labels { flex: none; width: 26px; display: grid; grid-template-rows: 14px repeat(7, var(--cell)); gap: var(--gap); padding: 3px 0; }
  .weekday, .month { font: 500 var(--axis-size)/1 var(--mono); color: var(--faint); display: flex; align-items: center; white-space: nowrap; }
  /* The two views overlap here. Clipped on the left only, where a squeezing
     view would spill over the labels; the last month's name may run into
     the card's padding on the right. */
  .stack { flex: 1; min-width: 0; display: grid; clip-path: inset(-8px -16px -8px 0); }
  .stack > * { grid-area: 1 / 1; transform-origin: calc(100% - 3px) 50%; }
  /* Past the newest weeks, a further swipe moves the tablet's strip of cards. */
  .scroller { min-width: 0; overflow-x: auto; scroll-snap-type: x proximity; scroll-padding-left: 3px; }
  /* Whole weeks rarely fill the width exactly. The spare room goes on the
     left, so this week ends at the same right edge as the year's, which
     fills the width; once the weeks overflow, the margin comes to nothing.
     Clipped, so a month name over this week, wider than a small square,
     can't make the weeks scroll a few pixels (the scroller cuts it there anyway). */
  .scroller > .heat { margin-left: auto; overflow: clip; }
  .heat {
    display: grid; grid-template-rows: 14px repeat(7, var(--cell)); grid-auto-flow: column; gap: var(--gap);
    grid-auto-columns: var(--cell); width: max-content;
    /* Room for the picked Day's outline, which the scroller would clip. */
    padding: 3px;
  }
  /* Year: 53 narrow columns in the same rows. */
  .yheat { grid-auto-columns: var(--ycell); column-gap: var(--ygap); justify-content: end; width: auto; }
  /* Here the corner tick can be wider than its column, so it reads as a cap
     cut along a slant, at most 4 px deep at its shallow side. */
  .yheat .h { aspect-ratio: auto; height: 100%; border-radius: 2px; }
  .yheat .h.sick-plus { --plus-up-h: var(--up); --plus-up-y: var(--up-y); --plus-bar-y: var(--bar-y); }
  .yheat .h.sick-plus.marker-corner { --corner-size: calc(var(--ycell) + var(--sick-cap)); --corner-gap: var(--cap-gap); --plus-bar-h: var(--bar-cap); --plus-up-h: var(--up-cap); --plus-up-y: var(--up-cap-y); --plus-bar-y: var(--bar-cap-y); }
  .yheat .h.day-picked { outline-width: 1.5px; }
  /* Month names fade out early while zooming (--zoom-t runs 0 to 1), so they never show stretched. */
  .month { scroll-snap-align: start; align-items: flex-end; overflow: visible; opacity: clamp(0, (var(--zoom-t, 1) - .75) * 4, 1); }
  /* A Marker's corner tick, sized in the script. */
  .h { --corner-size: var(--tick); --corner-gap: var(--tick-gap); aspect-ratio: 1; border-radius: 4px; background: var(--well); padding: 0; border: 0; display: block; width: 100%; }
  /* Clear of the corner tick: a smaller plus centered at 40% across and 60%
     down. The two bars differ in size, so the same center takes different
     percentages for each. */
  .heat:not(.yheat) .h.sick-plus.marker-corner { --plus-size: 56%; --plus-arm: 20%; --plus-bar-x: 27.27%; --plus-bar-y: 62.5%; --plus-up-x: 37.5%; --plus-up-y: 72.73%; }
  button.h { cursor: pointer; position: relative; }
  /* Over the picked Day's ink outline too. */
  button.h:focus-visible { outline-color: var(--voucher); outline-offset: 1px; }
  .h1 { background: var(--heat-1); } .h2 { background: var(--heat-2); } .h3 { background: var(--heat-3); }
  /* Goal met. */
  .h4 { background: var(--goal-mark); }
  .h.blank { background: transparent; }
</style>
