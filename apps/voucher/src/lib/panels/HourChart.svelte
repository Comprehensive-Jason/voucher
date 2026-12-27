<script lang="ts">
  // Two twins share this chart (`measure`): Vouchers earned, from the log,
  // and Distraction time, from the minutes the phone reports per app and
  // hour (shown by blocklist), drawn over a salmon outline of the time
  // Unlocks allowed.
  //
  // Zoom: Day shows one Day hour by hour (below); Week and Month show a bar
  // per Day across the week (Monday first) or calendar month, with the same
  // stacking, ticks, and list, and arrows that step a whole week or month.
  //
  // Each Day's earnings hour by hour (its totals are in the list below): a bar per hour, split into a segment per
  // source and topped with its count, over faint tick lines. The strip under
  // the bars marks the hour the Daily goal was met with a star on Vouchers
  // earned, and each hour's Unlocks (a triangle and the Vouchers torn) on
  // Distraction time. Tap a bar to pick that hour: the others
  // fade and the line below lists its count per source (otherwise it lists
  // the whole Day's). Today shows first; swipe (or the arrows) back through
  // earlier Days, as far as the Ledger keeps logs. Past Days load as they
  // come near the screen.
  //
  // The Day view also shades time asleep behind the bars (nightsOf) and marks
  // the calendar's busy stretches in a thin lane under them (busyOf), each
  // keyed in the list when there is one; Week and Month leave them out.
  // Today's page has a thin line at the current time ($core/now.svelte.ts).
  //
  // Distraction time's list also says how often a blocked open (opening a
  // blocklisted app while nothing is unlocked) ended without an Unlock:
  // "Walked away 49 of 67", over the Day, week, or month in view (or the
  // picked Day), whichever hour is picked, since opens aren't kept by hour.
  //
  // Distraction time also has a switch to All apps: the minutes in every app
  // on all your devices, each moment counted on one ($lib/appTime.svelte.ts),
  // on the same chart. Bars stack by where an app stands (its blocklist, not
  // blocked, or Focused time), the list ranks the apps, and tapping one opens
  // its sheet, where an app on no blocklist can be added to one. Nothing
  // about Vouchers, sleep, or the calendar is drawn there. Switching between
  // the two, each blocklist's block keeps its place at the bottom of a bar and
  // shrinks or grows to its size on the other's scale, while Not blocked and
  // Focus grow in on top or fold away, so a bar's Distractions read as part of
  // its whole.
  import { tick, untrack } from "svelte";
  import { ledger } from "$core/api";
  import { compareSources, groupOf, sourceOf, styleOf } from "$core/sources";
  import { blocklistOf } from "$core/blocklists";
  import { clock, dayLabel, HISTORY_DAYS_MAX, hourOf, hoursAndMinutes, minutesIntoDay, periodLabel, shiftDay, shortDate, periodShort } from "$core/time";
  import TrendCard from "$core/components/TrendCard.svelte";
  import Marker from "$core/components/Marker.svelte";
  import type { Blocklist, DaySummary, DayTotal, DeviceUsage, Entry, Source } from "$core/types";
  import ScrollCue from "$core/components/ScrollCue.svelte";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import { growBar, ms, zoomFade } from "$core/motion";
  import { wheelScroll } from "$core/wheel";
  import { selection } from "$core/selection.svelte";
  import Legend from "$core/components/Legend.svelte";
  import HourAxis from "$core/components/HourAxis.svelte";
  import { inCurfew } from "$core/curfew.svelte";
  import { appTime, BROWSER, FOCUS, FREE, standingOf, type Standing } from "$lib/appTime.svelte";
  import AppSheet from "$lib/components/AppSheet.svelte";
  import { hhmm } from "$lib/rules";
  import { clock as clockOf, dayOfMoment, hourOfMoment, notes } from "$core/notes.svelte";
  import type { Marker as MarkerNote } from "$core/types";
  import { healthGranted, onWindows, requestHealth } from "$lib/device";
  import { now as clockNow } from "$core/now.svelte";

  let listEl = $state<HTMLDivElement>();
  /** One page's exact width. Pages fill the scroller, which can be a fraction
   *  of a pixel wide, while clientWidth is whole pixels: stepping by it drifts
   *  a little per page, and far back in time the page before showed as a
   *  sliver on the left until scroll snapping caught up. The computed width is
   *  exact and ignores the zoom's scale transform. */
  function pageWidth(el: HTMLElement): number {
    const known = widths.get(el);
    if (known) return known;
    const first = el.firstElementChild;
    return (first && parseFloat(getComputedStyle(first).width)) || el.clientWidth;
  }
  /** Each scroller's page width, kept by a ResizeObserver (below), so a
   *  scroll event reads it without making the browser restyle the page. */
  const widths = new WeakMap<Element, number>();
  $effect(() => {
    const el = zoom === "day" ? scroller : periodScroller;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => refit(el));
    ro.observe(el);
    // Scrolling the chart by hand takes over from a slide to a Day picked
    // elsewhere. Only what scrolls it: not a tap, or scrolling the page over it.
    const off = new AbortController(), listen = { passive: true, signal: off.signal };
    let from = { x: 0, y: 0 };
    el.addEventListener("touchstart", (e) => { from = { x: e.touches[0].clientX, y: e.touches[0].clientY }; }, listen);
    el.addEventListener("touchmove", (e) => {
      const { clientX, clientY } = e.touches[0];
      if (Math.abs(clientX - from.x) > Math.abs(clientY - from.y)) landing = null;
    }, listen);
    // wheelScroll has already prevented the wheel it turns a page with.
    el.addEventListener("wheel", (e) => { if (e.defaultPrevented || e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) landing = null; }, listen);
    el.addEventListener("keydown", (e) => { if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) landing = null; }, listen);
    return () => { ro.disconnect(); widths.delete(el); off.abort(); };
  });

  let { today, timeZone, tall = false, firstDay, measure = "earned", blocklists = {}, sources = {}, morning = "06:00:00", device = null }: {
    today: DaySummary; timeZone: string; tall?: boolean;
    /** What the bars count: Vouchers earned, or minutes in Distractions. */
    measure?: "earned" | "distraction";
    /** Distraction time only: each app takes its blocklist's colour. */
    blocklists?: Record<string, Blocklist>;
    /** Distraction time only, for All apps: the sources (for Focused time's apps), and when a Loosening applies. */
    sources?: Record<string, Source>;
    morning?: string;
    /** Distraction time only: this device's blocked opens today, fresher than the Ledger's for today. */
    device?: DeviceUsage | null;
    /** The oldest Day whose log the Ledger keeps; without it, only today shows. */
    firstDay?: string;
  } = $props();

  /** Distraction time on All apps. */
  const all = $derived(measure === "distraction" && appTime.all);

  const FIRST_HOUR = 6;
  // The whole Day, 06:00 to 06:00: Vouchers earned during Curfew count too,
  // and Curfew's hours are shaded in the night colour.
  const HOURS = 24;
  /** A clock hour's column: 06:00 first, 05:00 last. */
  const columnOf = (h: number) => (h - FIRST_HOUR + 24) % 24;
  const hourOfColumn = (i: number) => (FIRST_HOUR + i) % 24;
  // The chart's height. A tall card gives it up to CHART_MAX, but never at
  // the list's expense: on a short card (a phone's, or a small window's) the
  // chart gives up height, down to CHART_MIN, until the list below shows
  // listRoom (four and a half rows, so a half row says there's more). The
  // room asked for is fixed, not the list's length, so the chart keeps its
  // height when an hour is picked or the Day changes.
  const CHART_MAX = 150, CHART_MIN = 84;
  /** This device can't count minutes: the foot says what to turn on. */
  const measureless = $derived(measure === "distraction" && !onWindows && device?.measured === false);
  /** The foot takes its room from the list, not the chart. All apps is mostly its list. */
  const listRoom = $derived(all ? 220 : measureless ? 108 : 138);
  let fitted = $state(CHART_MAX);
  const chart = $derived(tall ? fitted : CHART_MIN);
  let listFrame = $state<HTMLDivElement>();
  /** Until the first fit lands, the bars take their heights without growing
   *  or shrinking into them, so a short card doesn't open on a shrinking chart. */
  let fitting = $state(true);
  $effect(() => {
    const el = listFrame, room = listRoom;
    if (!tall || !el) return;
    // Any height the chart gives up goes to the list's frame, so one step
    // lands it on the room asked for, and the next measure changes nothing.
    // The first fit can take two passes (the head settles a frame late), so
    // the bars start animating two frames after the last pass, not the first.
    let pass = 0;
    const ro = new ResizeObserver(() => {
      fitted = Math.min(CHART_MAX, Math.max(CHART_MIN, fitted + el.clientHeight - room));
      const mine = ++pass;
      if (fitting) requestAnimationFrame(() => requestAnimationFrame(() => { if (mine === pass) fitting = false; }));
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  /** The first Day to go back to: the Ledger's, or on All apps its first one when that's earlier
   *  (a new Ledger gets the Days Android still had). */
  const oldest = $derived(all && appTime.first && (!firstDay || appTime.first < firstDay) ? appTime.first : firstDay);
  /** Every Day from the oldest to today, oldest first, so any Day the
   *  history grid offers can be shown. Days older than the kept log show their
   *  total without the hour-by-hour detail. */
  const days = $derived.by(() => {
    const out: string[] = [];
    if (oldest && oldest < today.day) {
      for (let d = oldest; d < today.day && out.length < 3650; d = shiftDay(d, 1)) out.push(d);
    }
    out.push(today.day);
    return out;
  });

  let past = $state<Record<string, DaySummary>>({});
  /** Week and Month: the width of the strip under the bars, for whether each
   *  Day's count of Vouchers torn fits under its bar (below). */
  let stripWidth = $state(0);
  /** Which page is in view, counted back from today: Days added before the first then leave it where it is. */
  let daysBack = $state(0);
  /** Held to the Days there are: while the card changes width, its scroll can briefly point past them. */
  const shown = $derived(Math.max(0, Math.min(days.length - 1, days.length - 1 - daysBack)));
  let scroller = $state<HTMLDivElement>();
  const summaryOf = (day: string) => (day === today.day ? today : past[day]);

  /** Whether to offer Health Connect on a Day without a night: only on a
   *  phone or tablet without access, while no Day in view has a night (one
   *  would mean another device already reads it). */
  let healthHere = $state<boolean | null>(null);
  $effect(() => {
    if (onWindows) return;
    const check = () => healthGranted().then((g) => (healthHere = g));
    check();
    const recheck = () => document.visibilityState === "visible" && check();
    document.addEventListener("visibilitychange", recheck);
    return () => document.removeEventListener("visibilitychange", recheck);
  });
  const askHealth = $derived(healthHere === false && !days.some((d) => summaryOf(d)?.sleep));
  const current = $derived(summaryOf(days[shown]));
  // ---- Drawing only what's near ----
  // Every Day back to the Ledger's first keeps its page in the row, so
  // scrolling, snapping, and the arrows work as before, but only the page in
  // view and NEAR pages either side hold a chart (about 150 elements each);
  // the rest are empty pages of the same width. Drawn, a hundred Days were
  // most of the dashboard's layout objects, paid for on every frame that
  // touched the page. The window follows `shown` (or `page` in Week and
  // Month), which moves as soon as a swipe passes half way, so the next page
  // is drawn well before it comes into view, and a page passed on a long
  // scroll is drawn as it nears.
  const NEAR = 2;
  const near = (index: number, at: number) => Math.abs(index - at) <= NEAR;

  // Segments stack in the order sources are listed everywhere
  // (compareSources), so a source sits at the same place in every bar (the
  // first at the bottom). Days past the kept log come last.
  type Part = { id: string; name: string; color: string; n: number };
  const EARLIER = "Earlier, by source not kept";
  const minutes = $derived(measure === "distraction");
  /** Distraction time counts by blocklist, not by app: each app's or site's
   *  minutes go to the blocklist the measuring device said it was on (it
   *  knows each app's package, and which apps are games), or else to the
   *  blocklist naming an app of that name or that site, or else to Other. That keeps the bars and
   *  the list to a handful of rows, each in its blocklist's colour. */
  const OTHER: Part = { id: "~other", name: "Other", color: "var(--other)", n: 0 };
  function listPart(app: string, said?: string): Part {
    const id = said && blocklists[said] ? said : blocklistOf(app, blocklists);
    return id ? { id, name: blocklists[id].name, color: blocklists[id].color, n: 0 } : { ...OTHER };
  }
  /** Adds an app's minutes to its blocklist's part. */
  function addTo(counts: Map<string, Part>, app: string, m: number, lists?: Record<string, string>) {
    const fresh = listPart(app, lists?.[app]);
    const part = counts.get(fresh.id) ?? fresh;
    part.n += m;
    counts.set(fresh.id, part);
  }
  /** Blocklists first (at the bottom of a bar), then Other, Browsers, and Focused time. */
  const rankOf = (id: string) => (id === FOCUS ? 3 : id === BROWSER ? 2 : id === OTHER.id || id === FREE ? 1 : 0);
  function partsOf(counts: Map<string, Part>): Part[] {
    return [...counts.values()].sort((a, b) => minutes
      ? rankOf(a.id) - rankOf(b.id) || a.name.localeCompare(b.name) || a.id.localeCompare(b.id)
      : Number(a.id === EARLIER) - Number(b.id === EARLIER) || compareSources(a, b));
  }
  /** A bar's segments, top to bottom: neighbours of one colour (apps on the
   *  same blocklist) join into one block, so a bar doesn't turn to stripes. */
  function segmentsOf(counts: Map<string, Part>): Part[] {
    const out: Part[] = [];
    for (const p of partsOf(counts).reverse()) {
      const last = out.at(-1);
      if (minutes && last && last.color === p.color) out[out.length - 1] = { ...last, n: last.n + p.n };
      else out.push(p);
    }
    return out;
  }
  /** Minutes in clock hour `h` the most-silent device wasn't watching. */
  const silentAt = (summary: DaySummary | undefined, h: number) =>
    Math.max(0, ...Object.values(summary?.silent ?? {}).map((hours) => hours[h] ?? 0));
  /** Markers in clock hour `h` of `day`. */
  const marksAt = (day: string, h: number) => notes.on(day).filter((m) => Math.floor(hourOfMoment(m.at)) === h);
  /** The lane above the plot that holds the Markers' flags, one per column,
   *  clear of the bars and their counts. It keeps its height on a Day with
   *  none, as the strip under the bars does, so adding one doesn't move the chart. */
  const LANE = 14;
  /** A bar's tooltip lines for its Markers: each one's time and text. */
  const markTitle = (marks: MarkerNote[]) => marks.map((m) => `${clockOf(m.at)} ${m.text}`);
  $effect(() => { notes.load(); });

  // ---- Sleep and events, in the Day view only ----
  /** A stretch of the Day, in minutes from its 06:00, clipped to the Day. */
  type Span = { a: number; b: number };
  function clip(day: string, from: string, to: string): Span | null {
    const a = Math.max(0, minutesIntoDay(from, day, timeZone)), b = Math.min(1440, minutesIntoDay(to, day, timeZone));
    return b > a ? { a, b } : null;
  }
  /** The nights asleep inside the Day's 06:00 to 06:00: the end of the one
   *  that ended this morning (the Day's own) and the start of the one that
   *  began that evening (the next Day's, once loaded), each clipped. */
  function nightsOf(day: string) {
    return [summaryOf(day)?.sleep, summaryOf(shiftDay(day, 1))?.sleep].flatMap((sleep) => {
      const span = sleep && clip(day, sleep.bedtime, sleep.wake);
      return span ? [{ ...span, sleep }] : [];
    });
  }
  /** The Day's busy stretches from its calendar events, overlaps merged. */
  const busyOf = (day: string) => (summaryOf(day)?.calendar?.busy ?? []).flatMap(([from, to]) => clip(day, from, to) ?? []);
  /** Where a stretch sits over the hour columns (CSS left and width): each
   *  hour is its column, and a stretch crossing an hour's edge spans the gap
   *  between. --g is the columns' gap. */
  const xOf = (m: number) => `(100% - 23 * var(--g)) / 24 * ${m / 60} + var(--g) * ${Math.min(23, Math.floor(m / 60))}`;
  const spanStyle = (s: Span) => `left: calc(${xOf(s.a)}); width: calc(${xOf(s.b)} - (${xOf(s.a)}))`;
  /** Where the current time falls on a Day, in minutes from its 06:00: only
   *  on today, and not past its end (after 06:00, before the new Day's answer). */
  const nowOn = (day: string) => {
    if (day !== today.day) return null;
    const m = minutesIntoDay(clockNow.iso, day, timeZone);
    return m >= 0 && m < 1440 ? m : null;
  };
  /** A night as the list and tooltips write it: "Slept 23:40 to 07:10". */
  const sleptText = (s: { bedtime: string; wake: string }) => `Slept ${clock(s.bedtime, timeZone)} to ${clock(s.wake, timeZone)}`;

  /** Minutes Unlocked in each clock hour (midnight first): each tear runs on
   *  from the Unlock before it, if that was still going. */
  function unlockedByHour(log: Entry[]): number[] {
    const out = Array<number>(24).fill(0);
    const hourCache = new Map<number, number>();
    const hourAt = (ms: number) => {
      const key = Math.floor(ms / 1_800_000); // half hours, for zones a half hour off
      if (!hourCache.has(key)) hourCache.set(key, hourOf(new Date(key * 1_800_000).toISOString(), timeZone));
      return hourCache.get(key)!;
    };
    let end = 0;
    const tears = log.filter((e): e is Extract<Entry, { kind: "redeemed" }> => e.kind === "redeemed").sort((a, b) => a.at.localeCompare(b.at));
    for (const t of tears) {
      const start = Math.max(Date.parse(t.at), end);
      end = start + t.minutes * 60_000;
      for (let at = start; at < end; at += 60_000) out[hourAt(at)]++;
    }
    return out;
  }
  // ---- All apps ----
  /** Where each app stands now, worked out once per app. */
  const standings = $derived(Object.fromEntries(Object.entries(all ? appTime.apps : {})
    .map(([pkg, app]) => [pkg, standingOf(app, blocklists, sources)])));
  function addStanding(counts: Map<string, Part>, pkg: string, m: number) {
    const at: Standing = standings[pkg];
    const part = counts.get(at.id) ?? { id: at.id, name: at.name, color: at.color, n: 0 };
    part.n += m;
    counts.set(at.id, part);
  }
  const sumOf = (hours: number[]) => hours.reduce((a, b) => a + b, 0);
  /** A length of time in the list: "47 min" or "2h24". */
  const spent = (m: number) => (m < 60 ? `${m} min` : hoursAndMinutes(m));

  function columnsOf(day: string) {
    const summary = summaryOf(day);
    const cols = Array.from({ length: HOURS }, () => ({ counts: new Map<string, Part>(), total: 0, redeemed: 0, unlocked: 0 }));
    const colOf = columnOf;
    if (all) {
      for (const [pkg, hours] of Object.entries(appTime.days[day] ?? {})) hours.forEach((m, h) => {
        if (!m) return;
        addStanding(cols[colOf(h)].counts, pkg, m);
        cols[colOf(h)].total += m;
      });
      return cols.map((c) => ({ ...c, parts: partsOf(c.counts), segments: segmentsOf(c.counts) }));
    }
    if (minutes) {
      for (const [app, hours] of Object.entries(summary?.usage ?? {})) {
        hours.forEach((m, h) => {
          if (!m) return;
          const col = cols[colOf(h)];
          addTo(col.counts, app, m, summary?.usage_lists);
          col.total += m;
        });
      }
      unlockedByHour(summary?.log ?? []).forEach((m, h) => (cols[colOf(h)].unlocked += m));
      // The Vouchers torn in each hour, for the triangles under the bars.
      for (const e of summary?.log ?? []) if (e.kind === "redeemed") cols[colOf(hourOf(e.at, timeZone))].redeemed += e.tickets;
      return cols.map((c) => ({ ...c, parts: partsOf(c.counts), segments: segmentsOf(c.counts) }));
    }
    for (const e of summary?.log ?? []) {
      const h = hourOf(e.at, timeZone);
      const col = columnOf(h);
      if (e.kind === "earned") {
        const { name, color } = sourceOf(e.task);
        const part = cols[col].counts.get(name) ?? { id: groupOf(e.task.split(":")[0]), name, color, n: 0 };
        part.n++;
        cols[col].counts.set(name, part);
        cols[col].total++;
      } else if (e.kind === "redeemed") cols[col].redeemed += e.tickets;
    }
    // Bars draw top to bottom, so the first source in the order ends up lowest.
    return cols.map((c) => ({ ...c, parts: partsOf(c.counts), segments: segmentsOf(c.counts) }));
  }
  /** What the line under the chart lists: the picked hour, or the whole Day. */
  function breakdownOf(cols: ReturnType<typeof columnsOf>, pick: number | null) {
    if (pick !== null) {
      const c = cols[pick];
      const hour = hourOfColumn(pick);
      const label = `${String(hour).padStart(2, "0")}:00 to ${String((hour + 1) % 24).padStart(2, "0")}:00`;
      return { label, parts: c.parts, redeemed: c.redeemed, unlocked: c.unlocked };
    }
    const all = new Map<string, Part>();
    for (const c of cols) for (const p of c.parts) {
      const sum = all.get(p.name) ?? { ...p, n: 0 };
      sum.n += p.n;
      all.set(p.name, sum);
    }
    return { label: "All Day", parts: partsOf(all), redeemed: cols.reduce((n, c) => n + c.redeemed, 0), unlocked: cols.reduce((n, c) => n + c.unlocked, 0) };
  }
  /** The top tick line's number: the smallest even number at or above the
   *  busiest hour, and at least 2, so the half-way line is a whole number. */
  function topOf(cols: { total: number; unlocked: number }[]): number {
    const max = Math.max(0, ...cols.map((c) => Math.max(c.total, c.unlocked)));
    // All apps: a whole hour in Day, and an even number of hours in Week and Month.
    if (all) return zoom === "day" ? 60 : Math.max(120, Math.ceil(max / 120) * 120);
    return Math.max(2, max + (max % 2));
  }
  // Two tick lines that never move, at half and full height; their numbers
  // follow the Day's busiest hour (topOf), and bars scale to match. Segments
  // never drop below MIN_SEGMENT, and the count on top says exactly how many.
  const LABEL = 14;
  const MIN_SEGMENT = 3;
  const plot = $derived(chart - LABEL);
  const tickText = (n: number) => (all && zoom !== "day" ? `${n / 60}h` : n);
  /** A bar's height: an hour's apps, each rounded to the minute, can add up to a little over 60. */
  const heightOf = (c: { total: number; segments: Part[] }, unit: number) => Math.min(plot, Math.max(c.total * unit, c.segments.length * MIN_SEGMENT));
  /** The 1 px between a bar's segments (.bar's gap). */
  const SEG_GAP = 1;
  /** A bar's segments bottom first, each with its height: MIN_SEGMENT, and
   *  its share by minutes of the rest of heightOf's. Each has its own height,
   *  not a flex share, so a segment kept across a change (a blocklist's,
   *  between Distractions and All apps) moves on its own while others grow in
   *  or fold away. Bottom first because the bar stacks upward (.bar), and
   *  Svelte keeps the segments that stay ahead of those folding away, so
   *  those fold away on top, where they were. */
  function stackOf(c: { total: number; segments: Part[] }, unit: number) {
    const k = c.segments.length, sum = c.segments.reduce((a, s) => a + s.n, 0);
    const rest = Math.max(0, heightOf(c, unit) - k * MIN_SEGMENT - Math.max(0, k - 1) * SEG_GAP);
    return c.segments.map((seg) => ({ key: segKey(seg), color: seg.color, h: MIN_SEGMENT + (sum ? (rest * seg.n) / sum : 0) })).reverse();
  }
  /** Which segment is which across a change: a source by name (Vouchers
   *  earned), a blocklist by id, and Other in Distractions is Not blocked in All apps. */
  const segKey = (p: Part) => (!minutes ? p.name : p.id === OTHER.id ? FREE : p.id);
  function unitOf(cols: { total: number; unlocked: number }[]) {
    return plot / topOf(cols);
  }

  async function load(index: number) {
    const day = days[index];
    if (!day || day === today.day || past[day]) return;
    try { past[day] = await ledger<DaySummary>("GET", `/day?date=${day}`); } catch { /* stays blank */ }
  }

  // ---- The shared Day and span ----
  // Whatever Day and span another card picks, this one shows (selection.svelte.ts);
  // what's picked or scrolled to here, the others show.
  const me = $derived(measure);
  // Opened again (back on Trends, say), it shows them too, even when the last change was its own.
  let opened = false;
  /** Where the chart is sliding to for a Day picked on another card: the
   *  page's first Day (null for the latest page, whichever Day starts it by
   *  then), and the bar to pick there. Until it lands, the pages it passes
   *  are nobody's choice, so none is shared. */
  let landing: { on: string | null; pick: number | null } | null = null;
  const landingIn = (list: string[]) => (!landing ? -1 : landing.on === null ? list.length - 1 : list.indexOf(landing.on));
  /** Whether the chart is scrolling, by hand or on its own. */
  let moving = false;
  /** Slides to page `index`. True if it was there already, at rest. */
  function slideTo(el: HTMLElement, list: string[], index: number, pick: number | null): boolean {
    const there = restsOn(el, index);
    if (there && !landing) return true;
    // A slide under way passes pages, this one maybe: it's sent here all the same.
    landing = { on: index >= list.length - 1 ? null : list[index], pick };
    el.scrollTo({ left: index * pageWidth(el), behavior: there ? "instant" : "smooth" });
    return false;
  }
  $effect(() => {
    selection.seq;
    untrack(() => { if (!opened || selection.from !== me) follow(); opened = true; });
  });
  async function follow() {
    const want = selection.day ?? today.day;
    if (selection.span !== zoom) await setZoom(selection.span, want);
    // Day slides to that Day; Week or Month slides to the page holding it,
    // with its bar picked if a Day was picked.
    if (zoom !== "day") {
      if (!periodScroller) return;
      let index = pages.indexOf(zoom === "week" ? mondayOf(want) : monthOf(want));
      if (index < 0) index = want < pages[0] ? 0 : pages.length - 1;
      const at = daysOf(pages[index]).indexOf(want);
      const pick = selection.picked && at >= 0 ? at : null;
      // Passing other pages would clear the pick, so it's made once the scroll lands.
      if (slideTo(periodScroller, pages, index, pick)) periodPick = pick;
      return;
    }
    if (!scroller) return;
    let index = days.indexOf(want);
    if (index < 0) index = want < days[0] ? 0 : days.length - 1;
    if (!slideTo(scroller, days, index, null)) onToday = index >= days.length - 1;
  }
  /** Keeps a scroller's page width. When it changes (a window resized, a tablet
   *  turned), the same scroll offset is another page, many Days off far back,
   *  so the chart is put back on the page it was on, or was sliding to. */
  function refit(el: HTMLElement) {
    const was = widths.get(el);
    widths.delete(el);
    const w = pageWidth(el);
    widths.set(el, w);
    if (was === undefined || !w || was === w) return;
    const day = zoom === "day", list = day ? days : pages;
    let index = landingIn(list);
    if (index < 0) index = day ? shown : page;
    if (restsOn(el, index)) return;
    landing = { on: index >= list.length - 1 ? null : list[index], pick: landing ? landing.pick : periodPick };
    if (day) onToday = index >= list.length - 1;
    el.scrollLeft = index * w;
  }
  /** Whether a scroller is on page `index`, not just passing it. */
  const restsOn = (el: HTMLElement, index: number) => Math.abs(el.scrollLeft - index * pageWidth(el)) < 2;
  /** A scroll ended. One to a Day picked elsewhere that was cut short (a busy
   *  device can drop a long slide part way) finishes at once; anything else
   *  was scrolled here, and is shared. */
  function settled() {
    const el = zoom === "day" ? scroller : periodScroller;
    if (!el) return;
    refit(el);
    if (zoom === "day") onScroll(); else onPeriodScroll();
    moving = false;
    if (landing) {
      const index = landingIn(zoom === "day" ? days : pages);
      if (index >= 0 && !restsOn(el, index)) { el.scrollLeft = index * pageWidth(el); return; }
      if (zoom !== "day" && index >= 0) periodPick = landing.pick;
      landing = null;
      return;
    }
    if (zoom !== "day") sharePage();
    // The shared Day itself changes nothing, and a pick of it stays a pick.
    else if (days[shown] !== (selection.day ?? today.day) && !beforeOldest(days[shown])) share(days[shown]);
  }
  /** Tells the other cards the Day this one settled on (null for today). */
  function share(day: string | undefined, picked = false) {
    if (day) selection.set(me, { day: day === today.day ? null : day, picked });
  }
  /** Whether the shared Day is one All apps has from before this chart's first,
   *  `first`: the chart waits there, and doesn't pull the others along to it. */
  const beforeOldest = (first: string) => first === (zoom === "day" ? days[0] : pages[0]) && selection.day !== null && selection.day < first;
  /** After a swipe or step in Week or Month: the shared Day stays if it's on
   *  the new page, else becomes the page's latest Day so far. */
  function sharePage() {
    if (!pages[page] || beforeOldest(pages[page])) return;
    const onPage = daysOf(pages[page]);
    const now = selection.day ?? today.day;
    if (!onPage.includes(now)) share(onPage.filter((d) => d <= today.day).at(-1));
  }

  // The picked hour, on the Day in view; moving to another Day lets it go.
  let pick = $state<number | null>(null);
  // The list keeps the Day's sources in place whichever hour is picked, so it
  // doesn't jump; an hour without a source shows a dash for it.
  const breakdown = $derived.by(() => {
    const cols = columnsOf(days[shown]);
    const day = breakdownOf(cols, null);
    const now = pick === null ? day : breakdownOf(cols, pick);
    const rows = day.parts.map((p) => ({ ...p, n: now.parts.find((q) => q.name === p.name)?.n ?? 0 }));
    // Distraction time lists the most-used app first.
    if (minutes) rows.sort((a, b) => b.n - a.n || a.name.localeCompare(b.name));
    // The Daily goal for the whole Day, whichever hour is picked: when it was met, or how far it got.
    const goal = !current ? "–" : current.goal_met_at ? `met ${clock(current.goal_met_at, timeZone)}` : `${current.earned} of ${current.goal}`;
    // Opens aren't kept by hour, so the whole Day's show whichever hour is picked, as the goal does.
    const opens = minutes ? opensOf(days[shown]) : { opens: 0, walked: 0 };
    return { label: now.label, total: rows.reduce((n, r) => n + r.n, 0), rows, redeemed: now.redeemed, goal, goalMet: !!current?.goal_met, unlocked: now.unlocked, opens };
  });
  /** The hour the Daily goal was met, on the Day in view (a gold star under its
   *  bar). Vouchers earned only: Distraction time's strip holds the Unlocks. */
  function goalColOf(summary: DaySummary | undefined): number | null {
    if (minutes || !summary?.goal_met_at) return null;
    const h = hourOf(summary.goal_met_at, timeZone);
    return columnOf(h);
  }
  // ---- Week and Month ----
  // Each is a row of pages, one week (Monday first) or calendar month per
  // screen width, back to the Ledger's first Day: swipe or use the arrows,
  // as with Days. Switching zoom keeps the time in view: Week opens on the
  // week holding the Day you were on, and Day opens on the Day you picked.
  type Zoom = "day" | "week" | "month";
  let zoom = $state<Zoom>("day");
  let periodPick = $state<number | null>(null);
  let totals = $state<Record<string, DayTotal>>({});
  let periodScroller = $state<HTMLDivElement>();
  let pagesBack = $state(0);
  const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
  const weekdayOf = (d: string) => (new Date(`${d}T12:00:00Z`).getUTCDay() + 6) % 7; // Monday 0
  const mondayOf = (d: string) => shiftDay(d, -weekdayOf(d));
  const monthOf = (d: string) => `${d.slice(0, 7)}-01`;
  const nextMonth = (first: string) => { const [y, m] = first.split("-").map(Number); return new Date(Date.UTC(y, m, 1, 12)).toISOString().slice(0, 10); };
  /** The first Day of every page, oldest first. */
  function pagesFor(zoom: Zoom): string[] {
    if (zoom === "day") return [] as string[];
    const start = oldest && oldest < today.day ? oldest : today.day;
    const out: string[] = [];
    if (zoom === "week") for (let d = mondayOf(start); d <= today.day && out.length < 400; d = shiftDay(d, 7)) out.push(d);
    else for (let d = monthOf(start); d <= today.day && out.length < 120; d = nextMonth(d)) out.push(d);
    return out;
  }
  const pages = $derived(pagesFor(zoom));
  const page = $derived(Math.max(0, Math.min(pages.length - 1, pages.length - 1 - pagesBack)));
  function daysOf(start: string): string[] {
    if (zoom === "week") return Array.from({ length: 7 }, (_, i) => shiftDay(start, i));
    const out: string[] = [];
    for (let d = start; d < nextMonth(start); d = shiftDay(d, 1)) out.push(d);
    return out;
  }
  function labelOf(index: number): string {
    const start = pages[index], back = pages.length - 1 - index;
    if (!start) return "";
    return periodLabel(zoom === "month" ? "month" : "week", start, today.day);
  }
  // The whole history, fetched once a Day when Week or Month is first opened
  // (or at once on Distraction time, whose Day view lists its walk-aways),
  // and again when a new Day starts; today's numbers come live from `today`.
  /** The Day the history was fetched on. */
  let fetched: string | null = null;
  $effect(() => {
    if ((zoom === "day" && !minutes) || fetched === today.day) return;
    const day = (fetched = today.day);
    const span = firstDay && firstDay < today.day ? Math.round((Date.parse(`${today.day}T12:00:00Z`) - Date.parse(`${firstDay}T12:00:00Z`)) / 86_400_000) + 1 : 1;
    // An answer for a Day that's since been asked for again (the fetch
    // before 06:00, landing after the new Day's) is dropped.
    ledger<DayTotal[]>("GET", `/history?days=${Math.min(HISTORY_DAYS_MAX, span)}`).then((list) => {
      if (fetched !== day) return;
      const next: Record<string, DayTotal> = {};
      for (const t of list) next[t.day] = t;
      totals = next;
    }).catch(() => { if (fetched === day) fetched = null; });
  });
  const totalOf = (day: string): DayTotal | undefined => (day === today.day
    ? { day, earned: today.earned, redeemed: today.redeemed, goal_met: today.goal_met, by_source: today.by_source, unlocked_minutes: today.unlocked_minutes,
        used: Object.fromEntries(Object.entries(today.usage ?? {}).map(([app, hours]) => [app, hours.reduce((a, b) => a + b, 0)])), used_lists: today.usage_lists } : totals[day]);
  function colsOf(start: string) {
    return daysOf(start).map((day) => {
      const t = totalOf(day);
      const counts = new Map<string, Part>();
      if (all) {
        for (const [pkg, hours] of Object.entries(appTime.days[day] ?? {})) addStanding(counts, pkg, sumOf(hours));
        const total = [...counts.values()].reduce((a, q) => a + q.n, 0);
        return { day, total, unlocked: 0, redeemed: 0, goal: false, parts: partsOf(counts), segments: segmentsOf(counts), future: day > today.day, marks: notes.on(day) };
      }
      if (minutes) {
        for (const [app, n] of Object.entries(t?.used ?? {})) if (n) addTo(counts, app, n, t?.used_lists);
        const total = [...counts.values()].reduce((a, q) => a + q.n, 0);
        return { day, total, unlocked: t?.unlocked_minutes ?? 0, redeemed: t?.redeemed ?? 0, goal: false, parts: partsOf(counts), segments: segmentsOf(counts), future: day > today.day, marks: notes.on(day) };
      }
      for (const [id, n] of Object.entries(t?.by_source ?? {})) {
        const { name, color } = styleOf(id);
        const part = counts.get(name) ?? { id: groupOf(id), name, color, n: 0 };
        part.n += n;
        counts.set(name, part);
      }
      // Days past the kept log have a total but no sources: one grey segment.
      const known = [...counts.values()].reduce((a, q) => a + q.n, 0);
      if (t && t.earned > known) counts.set(EARLIER, { id: EARLIER, name: EARLIER, color: "var(--faint)", n: t.earned - known });
      const total = [...counts.values()].reduce((a, q) => a + q.n, 0);
      return { day, total, unlocked: 0, redeemed: t?.redeemed ?? 0, goal: !!t?.goal_met, parts: partsOf(counts), segments: segmentsOf(counts), future: day > today.day, marks: notes.on(day) };
    });
  }
  /** A Day's blocked opens and how many ended without an Unlock, all devices
   *  together. Today's history is fetched once, so this device's own live
   *  counts stand in where they're ahead of it. */
  function opensOf(day: string): { opens: number; walked: number } {
    const t = totals[day];
    let opens = t?.opens ?? 0, walked = t?.walked ?? 0;
    if (day === today.day && device) { opens = Math.max(opens, device.blockedOpens); walked = Math.max(walked, device.closedWithoutTearing); }
    return { opens, walked: Math.min(walked, opens) };
  }
  function opensOver(list: string[]): { opens: number; walked: number } {
    return list.reduce((sum, d) => { const o = opensOf(d); return { opens: sum.opens + o.opens, walked: sum.walked + o.walked }; }, { opens: 0, walked: 0 });
  }
  const pageCols = $derived(pages[page] ? colsOf(pages[page]) : []);
  const periodBreakdown = $derived.by(() => {
    const all = new Map<string, Part>();
    for (const c of pageCols) for (const q of c.parts) { const sum = all.get(q.name) ?? { ...q, n: 0 }; sum.n += q.n; all.set(q.name, sum); }
    const picked = periodPick === null ? null : pageCols[periodPick];
    const rows = partsOf(all).map((q) => ({ ...q, n: picked ? picked.parts.find((r) => r.name === q.name)?.n ?? 0 : q.n }));
    if (minutes) rows.sort((a, b) => b.n - a.n || a.name.localeCompare(b.name));
    return { label: picked ? dayLabel(picked.day, today.day) : labelOf(page), total: rows.reduce((n, r) => n + r.n, 0), rows,
      redeemed: picked ? picked.redeemed : pageCols.reduce((n, c) => n + c.redeemed, 0),
      goal: picked ? (picked.goal ? "met" : "–") : `${pageCols.filter((c) => c.goal).length} of ${pageCols.filter((c) => !c.future).length} Days`,
      goalMet: picked ? picked.goal : pageCols.some((c) => c.goal),
      unlocked: picked ? picked.unlocked : pageCols.reduce((n, c) => n + c.unlocked, 0),
      opens: minutes ? opensOver(picked ? [picked.day] : pageCols.filter((c) => !c.future).map((c) => c.day)) : { opens: 0, walked: 0 } };
  });
  const shownBreakdown = $derived(zoom === "day" ? breakdown : periodBreakdown);
  // ---- All apps: the list, its total, and its minutes ----
  /** The Days All apps lists: the one in view, the picked one, or the page's so far. */
  const appDays = $derived(zoom === "day" ? [days[shown]] : periodPick !== null && pageCols[periodPick] ? [pageCols[periodPick].day] : pageCols.filter((c) => !c.future).map((c) => c.day));
  const appRows = $derived.by(() => {
    if (!all) return [];
    const by = new Map<string, number>();
    for (const day of appDays) for (const [pkg, hours] of Object.entries(appTime.days[day] ?? {})) {
      const m = zoom === "day" && pick !== null ? hours[hourOfColumn(pick)] : sumOf(hours);
      if (m) by.set(pkg, (by.get(pkg) ?? 0) + m);
    }
    return [...by].map(([pkg, m]) => ({ pkg, label: appTime.apps[pkg].label, m, at: standings[pkg] }))
      .sort((a, b) => b.m - a.m || a.label.localeCompare(b.label));
  });
  /** The Blocked key's colors: the blocklists with minutes in any bar on
   *  screen (the Day, or the whole page even when one Day is picked), in
   *  the order the bars stack them (left is the bottom). */
  const keyColors = $derived.by(() => {
    const seen = new Map<string, Part>();
    const shownDays = zoom === "day" ? [days[shown]] : pageCols.filter((c) => !c.future).map((c) => c.day);
    for (const day of shownDays) for (const [pkg, hours] of Object.entries(appTime.days[day] ?? {})) {
      const at = standings[pkg];
      if (at && blocklists[at.id] && sumOf(hours) > 0) seen.set(at.id, { id: at.id, name: at.name, color: at.color, n: 0 });
    }
    return partsOf(seen).map((p) => p.color);
  });
  /** The total beside the key: the picked hour's or Day's, or the whole page's. */
  const appTotal = $derived.by(() => {
    const total = appRows.reduce((n, r) => n + r.m, 0);
    if (zoom === "day" && pick !== null) return { total, what: `at ${String(hourOfColumn(pick)).padStart(2, "0")}:00` };
    if (zoom !== "day" && periodPick !== null) return { total, what: shownBreakdown.label };
    return { total, what: "" };
  });
  /** The app whose sheet is open, the Day it opened on (the last one in view it was used on), and in Week or Month the page. */
  let sheet = $state<{ pkg: string; day: string; span: { label: string; days: string[] } | null } | null>(null);
  const openSheet = (pkg: string) => (sheet = { pkg, day: appDays.findLast((d) => appTime.days[d]?.[pkg]) ?? appDays.at(-1)!,
    span: zoom === "day" ? null : { label: labelOf(page), days: daysOf(pages[page]) } });
  /** Changes once a Day, where `today` does on every refresh. */
  const todayDay = $derived(today.day);
  // What's on screen, a page either side, and the week before for an app's sheet.
  // Fetched on Distractions too, so switching to All apps has each bar's
  // whole to shrink its Distractions into, not an empty chart that fills later.
  $effect(() => {
    if (!minutes || (!all && appTime.tooOld)) return;
    const first = zoom === "day" ? days[shown] : pages[Math.max(0, page - 1)];
    const last = zoom === "day" ? shiftDay(days[shown], 1) : daysOf(pages[Math.min(pages.length - 1, page + 1)]).at(-1)!;
    const from = shiftDay(first, -7), to = last < todayDay ? last : todayDay;
    untrack(() => appTime.need(from, to, todayDay));
  });
  // Devices send their minutes every two minutes: today's, yesterday's last
  // after 06:00, and on its first run the 8 Days before. On Distractions just
  // today and yesterday, so the hours since the first fetch don't fold away and
  // grow back on switching; not at all from a Ledger without All apps.
  const beat = $derived(Math.floor(clockNow.ms / 120_000));
  $effect(() => {
    beat;
    if (!minutes || (!all && appTime.tooOld)) return;
    const to = todayDay;
    untrack(() => appTime.fetch(shiftDay(to, all ? -8 : -1), to).catch(() => {}));
  });
  /** True just after a switch between Distractions and All apps: only then do
   *  segments on the page in view grow in or fold away (growBar), so data that
   *  lands late, or pages out of view, change without it. */
  let morphing = $state(false);
  let morphTimer = 0, seenAll: boolean | null = null;
  // Changing between Distractions and All apps drops the picked bar.
  $effect.pre(() => {
    if (!minutes) return;
    const now = appTime.all;
    untrack(() => {
      pick = null; periodPick = null;
      if (seenAll !== null && seenAll !== now) {
        morphing = true;
        clearTimeout(morphTimer);
        morphTimer = window.setTimeout(() => (morphing = false), ms("move") + 60);
      }
      seenAll = now;
    });
  });

  /** Week and Month: the Markers of the picked Day, or else of the whole
   *  page, newest first. Past 3 the list keeps the 3 newest and a count of
   *  the rest, so a busy month doesn't push the sources out of view. */
  const MARK_ROWS = 3;
  const periodMarks = $derived.by(() => {
    if (zoom === "day") return { rows: [] as MarkerNote[], more: [] as MarkerNote[] };
    const picked = periodPick === null ? null : pageCols[periodPick];
    const all = [...(picked ? picked.marks : pageCols.flatMap((c) => c.marks))].sort((a, b) => b.at.localeCompare(a.at));
    return all.length > MARK_ROWS ? { rows: all.slice(0, MARK_ROWS), more: all.slice(MARK_ROWS) } : { rows: all, more: [] };
  });

  /** Bumped on each zoom change, so the new view plays its entrance once. */
  let entrance = $state(0);
  /** True while the new view's bars rise (the last of up to 31 starts 12 ms after the one before). */
  let entering = $state(false);
  let enteringTimer = 0;
  let zoomedOut = $state(true);
  const LEVELS: Zoom[] = ["day", "week", "month"];
  /** A switch made here: this card zooms, and the others follow. */
  async function pickZoom(z: Zoom) {
    // Opens on the shared Day, so every card lands on the same one.
    await setZoom(z, selection.day ?? today.day);
    selection.set(me, { span: z, picked: false });
  }
  async function setZoom(z: Zoom, at?: string) {
    if (z === zoom) return;
    // The time in view now: the shared Day, else the Day on screen, or the picked (else last) Day of the page.
    const anchor = at ?? (zoom === "day" ? days[shown]
      : periodPick !== null ? pageCols[periodPick]?.day
      : pageCols.filter((c) => !c.future).at(-1)?.day ?? today.day);
    zoomedOut = LEVELS.indexOf(z) > LEVELS.indexOf(zoom);
    // Which page opens is settled before the new view draws, so its first
    // frame already knows which page is in view (only that one plays the rise).
    let index: number;
    if (z === "day") {
      index = days.indexOf(anchor ?? today.day);
      if (index < 0) index = anchor && anchor < days[0] ? 0 : days.length - 1;
      daysBack = days.length - 1 - index; onToday = daysBack === 0;
    } else {
      const list = pagesFor(z);
      index = list.indexOf(z === "week" ? mondayOf(anchor ?? today.day) : monthOf(anchor ?? today.day));
      if (index < 0) index = anchor && anchor < list[0] ? 0 : list.length - 1;
      pagesBack = list.length - 1 - index;
    }
    zoom = z; landing = null; moving = false; periodPick = null; pick = null; entrance++;
    entering = true;
    clearTimeout(enteringTimer);
    enteringTimer = window.setTimeout(() => (entering = false), ms("move") + 31 * 12 + 60);
    await tick();
    if (z === "day") {
      if (scroller) scroller.scrollLeft = index * pageWidth(scroller);
      load(index - 1); load(index); load(index + 1);
    } else if (periodScroller) periodScroller.scrollLeft = index * pageWidth(periodScroller);
  }
  function onPeriodScroll() {
    if (!periodScroller) return;
    moving = true;
    const w = pageWidth(periodScroller), now = Math.round(periodScroller.scrollLeft / w);
    if (landing) {
      pagesBack = pages.length - 1 - now;
      periodPick = now === landingIn(pages) && restsOn(periodScroller, now) ? landing.pick : null;
      return;
    }
    if (now !== page) periodPick = null;
    pagesBack = pages.length - 1 - now;
  }
  function step(by: number) {
    landing = null;
    if (zoom === "day") go(by);
    else periodScroller?.scrollTo({ left: (page + by) * pageWidth(periodScroller), behavior: "smooth" });
  }
  const onLatest = $derived(zoom === "day" ? shown >= days.length - 1 : page >= pages.length - 1);
  const atStart = $derived(zoom === "day" ? shown === 0 : page === 0);
  function backToToday() {
    landing = null;
    if (zoom === "day") go(days.length - 1 - shown);
    else periodScroller?.scrollTo({ left: (pages.length - 1) * pageWidth(periodScroller), behavior: "smooth" });
  }

  function onScroll() {
    if (!scroller) return;
    moving = true;
    const w = pageWidth(scroller), now = Math.round(scroller.scrollLeft / w);
    if (now !== shown) pick = null;
    daysBack = days.length - 1 - now;
    if (!landing && Math.abs(scroller.scrollLeft - now * w) < 2) onToday = now >= days.length - 1;
    load(shown - 1); load(shown); load(shown + 1);
  }
  function go(by: number) {
    const target = Math.max(0, Math.min(days.length - 1, shown + by));
    onToday = target >= days.length - 1;
    scroller?.scrollTo({ left: target * pageWidth(scroller), behavior: "smooth" });
  }

  // Open on today, and move on to the new today when a Day is added, unless
  // scrolled back. Only a change in the number of Days does this: Today's
  // numbers refresh every few seconds, and snapping on each refresh pulled the
  // view back to today in the middle of a slide to yesterday.
  let onToday = $state(true);
  let lastCount = 0;
  $effect(() => {
    const count = days.length;
    const el = scroller;
    untrack(() => {
      if (!el || count === lastCount) return;
      lastCount = count;
      // Days that arrive after one was picked elsewhere, or during the slide
      // to it: the chart goes to that Day, not today or the oldest it had.
      // Not in the middle of a scroll by hand.
      let index = selection.day && (landing || !moving) ? days.indexOf(selection.day) : -1;
      if (index < 0) index = landingIn(days);
      if (index >= 0) {
        daysBack = count - 1 - index; onToday = daysBack === 0;
        el.scrollLeft = index * pageWidth(el);
        load(index - 1); load(index); load(index + 1);
        return;
      }
      // All apps can start earlier than the rest, so switching to it, or to
      // another device, adds or drops Days at the front: the one in view stays.
      if (!onToday) { el.scrollLeft = shown * pageWidth(el); return; }
      el.scrollLeft = el.scrollWidth;
      daysBack = 0;
      load(shown - 1);
    });
  });
  // The same for Week and Month.
  let lastPages = { zoom: "day" as Zoom, count: 0 };
  $effect(() => {
    const now = { zoom, count: pages.length }, el = periodScroller;
    untrack(() => {
      if (el && now.zoom === lastPages.zoom && now.count !== lastPages.count) {
        // As with Days: to the page holding the Day picked, once it's there.
        const day = landing || !moving ? selection.day : null;
        const index = day ? pages.indexOf(zoom === "week" ? mondayOf(day) : monthOf(day)) : -1;
        if (index >= 0) pagesBack = pages.length - 1 - index;
        el.scrollLeft = page * pageWidth(el);
      }
      lastPages = now;
    });
  });
  // A new Day moves every earlier one further back.
  let lastDay: string | null = null;
  $effect.pre(() => {
    const day = today.day;
    untrack(() => {
      if (lastDay && lastDay !== day) {
        if (!onToday) daysBack += Math.max(0, days.length - 1 - days.indexOf(lastDay));
        if (zoom !== "day" && pagesBack) pagesBack += Math.max(0, pages.length - 1 - pages.indexOf(zoom === "week" ? mondayOf(lastDay) : monthOf(lastDay)));
      }
      lastDay = day;
    });
  });
</script>

<TrendCard title={minutes ? "Distraction time" : "Vouchers earned"}
  nav={{ label: zoom === "day" ? dayLabel(days[shown], today.day) : labelOf(page), short: periodShort(zoom, zoom === "day" ? days[shown] : pages[page], today.day), back: !atStart, forward: !onLatest, onback: () => step(-1), onforward: () => step(1) }}
  today={{ show: !onLatest, onclick: backToToday }}>
  {#snippet tools()}
    <ZoomSwitch options={[{ id: "day", label: "Day" }, { id: "week", label: "Week" }, { id: "month", label: "Month" }]} value={zoom} onchange={(z) => pickZoom(z as Zoom)} />
  {/snippet}
  <!-- The card's parts, further apart on a tall card (.tall). -->
  <div class="body" class:tall class:fitting={tall && fitting}>
  <!-- A new zoom level grows in from the old one's scale (larger when zooming
       out, smaller when zooming in), and its bars rise one after another. -->
  {#key entrance}
  <div class="viewport" class:entering in:zoomFade={{ out: zoomedOut }}>
  {#if zoom === "day"}
  <div class="days noscrollbar" bind:this={scroller} use:wheelScroll={{ pages: true }} onscroll={onScroll} onscrollend={settled}>
    {#each days as day, di (day)}
      {#if !near(di, shown)}
        <!-- Out of reach: an empty page of the same width, drawn when it nears. -->
        <div class="day" aria-hidden="true"></div>
      {:else}
      {@const cols = columnsOf(day)}
      {@const unit = unitOf(cols)}
      {@const here = days[shown] === day}
      {@const goalCol = goalColOf(summaryOf(day))}
      {@const nowAt = nowOn(day)}
      <div class="day" class:here>
        <div class="chart" style="height: {chart + LANE}px; padding-top: {LANE}px">
          <!-- The Markers' lane: a flag over each hour holding one, above the bars and their counts. -->
          <div class="lane" style="height: {LANE}px">
            {#each cols as _, i}
              {@const marks = marksAt(day, hourOfColumn(i))}
              <div class:faded={here && pick !== null && pick !== i} title={marks.length ? markTitle(marks).join("\n") : undefined}>{#if marks.length}<i class="flag"></i>{/if}</div>
            {/each}
          </div>
          <!-- The night's sleep behind the bars, to the minute, and the calendar's busy stretches in a thin lane just under the baseline. -->
          {#each all ? [] : nightsOf(day) as n (n.sleep.wake)}<i class="asleep" style="{spanStyle(n)}; top: {LANE}px" title={sleptText(n.sleep)}></i>{/each}
          <div class="events">{#each all ? [] : busyOf(day) as s (s.a)}<i style={spanStyle(s)}></i>{/each}</div>
          {#if nowAt !== null}<i class="now" style="left: calc({xOf(nowAt)}); top: {LANE}px"></i>{/if}
          <div class="tick" style="bottom: {plot / 2}px"><span class="mono">{topOf(cols) / 2}</span></div>
          <div class="tick" style="bottom: {plot}px"><span class="mono">{topOf(cols)}</span></div>
          {#each cols as c, i}
            {@const quiet = minutes && !all && silentAt(summaryOf(day), hourOfColumn(i)) >= 15}
            {@const marks = marksAt(day, hourOfColumn(i))}
            {@const stack = stackOf(c, unit)}
            <button class="col pressdim" style="--i: {i}" class:faded={here && pick !== null && pick !== i} class:picked={here && pick === i} class:goal={i === goalCol} class:night={inCurfew(hourOfColumn(i))} class:silent={quiet}
              title={[quiet ? "Voucher wasn't watching for part of this hour, so its minutes may be missing" : "", ...markTitle(marks)].filter(Boolean).join("\n") || undefined}
              aria-label="{String(hourOfColumn(i)).padStart(2, '0')}:00, {c.total} {minutes ? "min used" : "earned"}" aria-pressed={here && pick === i}
              onclick={() => (pick = pick === i || (!c.total && !c.unlocked) ? null : i)}>
              {#if minutes && c.unlocked}<i class="allow" style="height: {c.unlocked * unit}px"></i>{/if}
              <!-- Nearly every hour has a bar on All apps, so only the picked one's count is written. -->
              {#if c.total && (!all || (here && pick === i))}<span class="mono n">{c.total}</span>{/if}
              <!-- Always drawn, even empty, so an hour's first segment grows in rather than appearing. -->
              <div class="bar">
                {#each stack as seg (seg.key)}<i style:--h="{seg.h}px" style:background={seg.color} transition:growBar={{ on: morphing && here }}></i>{/each}
              </div>
            </button>
          {/each}
        </div>
        <!-- Vouchers earned: a star in the hour the Daily goal was met. Distraction time: each hour's Unlocks,
             the count under its triangle, since an hour's column is narrower than the two side by side. -->
        {#if !all}<div class="dots" class:stack={minutes}>
          {#each cols as c, i}
            {#if i === goalCol}<div title="Daily goal met"><Marker kind="goal" size={tall ? 12 : 9} /></div>
            {:else}<div>{#if minutes && c.redeemed}<Marker kind="redeemed" size={tall ? 9 : 7} /><span class="mono tn">{c.redeemed}</span>{/if}</div>{/if}
          {/each}
        </div>{/if}
        <!-- A label every three hours, each over its own column. -->
        <HourAxis lead={16 - (tall ? 6 : 4)} gap={tall ? 6 : 4} />
      </div>
      {/if}
    {/each}
  </div>
  {:else}
    <div class="days noscrollbar" bind:this={periodScroller} use:wheelScroll={{ pages: true }} onscroll={onPeriodScroll} onscrollend={settled}>
      {#each pages as first, pi (first)}
        {#if !near(pi, page)}
          <div class="day period" aria-hidden="true"></div>
        {:else}
        {@const cols = colsOf(first)}
        {@const busiest = Math.max(0, ...cols.map((c) => c.total))}
        {@const top = topOf(cols)}
        {@const unit = plot / top}
        {@const n = cols.length}
        {@const here = pi === page}
        {@const gap = n > 7 ? 2 : tall ? 10 : 8}
        <!-- A month's columns can be narrower than a two-digit count (a phone's are about 7 px): when any
             count on the page would run into the next, every Day shows a triangle instead, and the list
             gives the count of the Day tapped. A digit is at most about 0.62 em wide in the mono fonts it may get. -->
        {@const digits = Math.max(0, ...cols.map((c) => (c.redeemed ? String(c.redeemed).length : 0)))}
        {@const countsFit = n <= 7 || !stripWidth || digits * (tall ? 10 : 9) * 0.62 <= (stripWidth - gap * (n - 1)) / n + gap - 2}
        <div class="day period" class:here style="--g: {gap}px">
          <div class="chart" style="height: {chart + LANE}px; padding-top: {LANE}px; grid-template-columns: repeat({n}, minmax(0, 1fr)); gap: {gap}px">
            <div class="lane" style="height: {LANE}px; grid-template-columns: repeat({n}, minmax(0, 1fr)); gap: {gap}px">
              {#each cols as c, i (c.day)}
                <div class:faded={here && periodPick !== null && periodPick !== i} title={c.marks.length ? markTitle(c.marks).join("\n") : undefined}>{#if c.marks.length}<i class="flag"></i>{/if}</div>
              {/each}
            </div>
            <div class="tick" style="bottom: {plot / 2}px"><span class="mono">{tickText(top / 2)}</span></div>
            <div class="tick" style="bottom: {plot}px"><span class="mono">{tickText(top)}</span></div>
            {#each cols as c, i (c.day)}
              {@const picked = here && periodPick === i}
              {@const counted = all ? picked : n <= 7 || picked || ((!here || periodPick === null) && c.total === busiest)}
              {@const stack = stackOf(c, unit)}
              <button class="col pressdim" class:faded={here && periodPick !== null && periodPick !== i} class:picked class:future={c.future} class:goal={c.goal}
                style="--i: {i}" aria-label="{c.day}, {c.total} {minutes ? "min used" : "earned"}" aria-pressed={picked} disabled={c.future}
                title={c.marks.length ? markTitle(c.marks).join("\n") : undefined}
                onclick={() => { periodPick = periodPick === i || (!c.total && !c.unlocked) ? null : i; share(c.day, periodPick !== null); }}>
                {#if minutes && c.unlocked}<i class="allow" style="height: {c.unlocked * unit}px"></i>{/if}
                <!-- A month's bars are too narrow for every count: it labels the busiest Day and the picked one. -->
                {#if c.total}{#if counted}<span class="mono n" class:last={all && n > 7 && i === n - 1}>{all ? spent(c.total) : c.total}</span>{:else}<span class="mono n blank"></span>{/if}{/if}
                <div class="bar">
                  {#each stack as seg (seg.key)}<i style:--h="{seg.h}px" style:background={seg.color} transition:growBar={{ on: morphing && here }}></i>{/each}
                </div>
              </button>
            {/each}
          </div>
          {#if !all}<div class="dots" style="grid-template-columns: repeat({n}, minmax(0, 1fr)); gap: {gap}px" bind:clientWidth={stripWidth}>
            <!-- A star under each Day that met the Daily goal, or the Vouchers torn that Day: a week's
                 triangle and count, a month's count alone (the list names the triangle), or its
                 triangle alone when the counts don't fit. -->
            {#each cols as c}
              {#if !minutes && c.goal}<div title="Daily goal met"><Marker kind="goal" size={tall ? 12 : n > 7 ? 8 : 9} /></div>
              {:else}<div>{#if minutes && c.redeemed}{#if n <= 7 || !countsFit}<Marker kind="redeemed" size={tall ? 9 : 7} />{/if}{#if countsFit}<span class="mono tn">{c.redeemed}</span>{/if}{/if}</div>{/if}
            {/each}
          </div>{/if}
          <div class="mono axis periodaxis" style="grid-template-columns: repeat({n}, minmax(0, 1fr)); gap: {gap}px">
            {#each cols as c, i}
              <span class:today={c.day === today.day}>{zoom === "week" ? ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][i] : [0, 7, 14, 21, 28].includes(i) ? i + 1 : ""}</span>
            {/each}
          </div>
        </div>
        {/if}
      {/each}
    </div>
  {/if}
  </div>
  {/key}
  {#if all}
  <!-- Reserve the selected time’s width so picking an hour never resizes the chart. -->
  <div class="keyline">
    <Legend items={[...(keyColors.length ? [{ kind: "split" as const, colors: keyColors, label: "Blocked" }] : []), { kind: "box", color: "var(--voucher-deep)", label: "Focus" }, { kind: "box", color: "var(--browser)", label: "Browsers" }, { kind: "box", color: "var(--other)", label: "Other" }]} />
    <span class="mono sum" aria-live="polite">{#if appRows.length}<b>{spent(appTotal.total)}</b> {appTotal.what}{/if}</span>
  </div>
  <div class="legend">
    <div class="lframe" bind:this={listFrame}>
    <ScrollCue target={listEl} foot={measureless} />
    <div class="list" class:scrolly={tall} bind:this={listEl}>
      {#each appRows as row (row.pkg)}
        {@const block = row.at.id === FREE && row.at.open.length > 0}
        <button class="app pressdim" aria-label="{row.label}, {spent(row.m)}, {row.at.tag || row.at.name}{block ? ", open to block" : ""}" onclick={() => openSheet(row.pkg)}>
          <Marker kind="source" color={row.at.color} /><span class="ellip">{row.label}</span>
          <span class="share"><i style="width: {(row.m / appRows[0].m) * 100}%; background: {row.at.color}"></i></span>
          <b class="mono">{spent(row.m)}</b>
          {#if block}<span class="block">Block</span>{:else}<span class="tag ellip">{row.at.id === BROWSER ? "Sites" : row.at.tag} ›</span>{/if}
        </button>
      {:else}
        <div class="row none empty">{appTime.tooOld ? "Update the Ledger to see every app here" : !appTime.answered(appDays) ? "" : appDays[0] === today.day ? "No app time yet" : "No app time kept here"}</div>
      {/each}
    </div>
    </div>
    {#if measureless}<p class="foot">Minutes need usage access on this device: turn it on in Rules, under Protection.</p>{/if}
  </div>
  {:else}
  <div class="legend">
    <!-- Outside the scrolling list, so it stays put when the list bounces. -->
    <div class="row head"><span class="mono when">{shownBreakdown.label}</span><span class="mono">{minutes ? `${shownBreakdown.total} min used` : `${shownBreakdown.total} earned`}</span></div>
    <div class="lframe" bind:this={listFrame}>
    <ScrollCue target={listEl} foot={measureless} />
    <div class="list" class:scrolly={tall} aria-live="polite" bind:this={listEl}>
    {#each shownBreakdown.rows as row (row.name)}
      <div class="row" class:zero={!row.n}><span class="mk"><Marker kind="source" color={row.color} /></span><span class="ellip">{row.name}</span><b class="mono">{row.n ? (minutes ? `${row.n} min` : row.n) : "–"}</b></div>
    {/each}
    {#if minutes}
      <!-- Unlocks: the minutes they allowed (the salmon outline on the bars) and the Vouchers torn (the triangles under them). -->
      {@const u = shownBreakdown.unlocked}
      {@const r = shownBreakdown.redeemed}
      {@const o = shownBreakdown.opens}
      <div class="row" class:zero={!u && !r}><span class="mk"><Marker kind="redeemed" /></span><span class="ellip">Unlocked</span><b class="mono">{[u ? `${u} min` : "", r ? `${r} torn` : ""].filter(Boolean).join(" · ") || "–"}</b></div>
      <!-- Blocked opens that ended without an Unlock: a green arrow turning back. -->
      {#if o.opens}
        <div class="row" title="Opened a blocked app {o.opens} {o.opens === 1 ? 'time' : 'times'} while nothing was unlocked, and left {o.walked} of them without unlocking">
          <span class="mk"><svg class="walkmark" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M10.4 10V6.6a2.6 2.6 0 0 0-2.6-2.6H2.2M4.6 1.4 2 4l2.6 2.6" fill="none" stroke="var(--voucher)" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
          <span class="ellip">Walked away</span><b class="mono">{o.walked} of {o.opens}</b>
        </div>
      {/if}
    {/if}
    <!-- The gold star under a bar: the hour the Daily goal was met, or a Day that met it. -->
    {#if !minutes}<div class="row goalrow" class:zero={!shownBreakdown.goalMet}><span class="mk"><Marker kind="goal" /></span><span class="ellip">Daily goal</span><b class="mono">{shownBreakdown.goal}</b></div>{/if}
    {#if minutes && zoom === "day" && Array.from({ length: 24 }, (_, h) => silentAt(summaryOf(days[shown]), h)).some((m) => m >= 15)}
      <div class="row"><span class="mk"><i class="silentmark"></i></span><span class="ellip">Not watched</span><b class="mono">{Array.from({ length: 24 }, (_, h) => silentAt(summaryOf(days[shown]), h)).reduce((a, b) => a + b, 0)} min</b></div>
    {/if}
    <!-- The Day view's nights asleep and calendar events, keyed as they're drawn. -->
    {#if zoom === "day"}
      {#each nightsOf(days[shown]) as n (n.sleep.wake)}
        <div class="row"><span class="mk"><i class="sleepmark"></i></span><span class="ellip">{sleptText(n.sleep)}</span><b class="mono">{hoursAndMinutes(n.sleep.asleep)}</b></div>
      {/each}
      {#if askHealth && !nightsOf(days[shown]).length}
        <div class="row zero"><span class="mk"></span><span class="ellip">Track sleep with Health Connect</span><button class="connect" onclick={() => requestHealth()}>Connect</button></div>
      {/if}
      {@const cal = current?.calendar}
      {#if cal?.events}
        {@const busy = pick === null ? cal.busy_minutes : cal.busy_hours[hourOfColumn(pick)] ?? 0}
        <div class="row" class:zero={!busy}><span class="mk"><i class="eventmark"></i></span><span class="ellip">{cal.events} {cal.events === 1 ? "event" : "events"}</span><b class="mono">{busy ? `${pick === null ? hoursAndMinutes(busy) : `${busy} min`} busy` : "–"}</b></div>
      {/if}
    {/if}
    {#if notes.on(days[shown] ?? "").length && zoom === "day"}
      {#each notes.on(days[shown]) as m (m.at)}
        <div class="row"><span class="mk"><Marker kind={m.rule ? "rule" : "note"} /></span><span class="ellip">{m.text}</span><b class="mono">{clockOf(m.at)}</b></div>
      {/each}
    {/if}
    <!-- Week and Month: the Markers on the page (or the picked Day), each with its Day's date and time. -->
    {#each periodMarks.rows as m (m.at)}
      <div class="row" title={m.text}><span class="mk"><Marker kind={m.rule ? "rule" : "note"} /></span><span class="ellip">{m.text}</span><b class="mono">{shortDate(dayOfMoment(m.at), today.day)} {clockOf(m.at)}</b></div>
    {/each}
    {#if periodMarks.more.length}
      <div class="row zero" title={periodMarks.more.map((m) => `${shortDate(dayOfMoment(m.at), today.day)} ${clockOf(m.at)} ${m.text}`).join("\n")}>
        <span class="mk"></span><span class="ellip">+{periodMarks.more.length} more {periodMarks.more.length === 1 ? "Marker" : "Markers"}</span><b class="mono"></b>
      </div>
    {/if}
    {#if minutes && !shownBreakdown.rows.length}
      <div class="row none empty">{zoom !== "day" ? `No Distraction time ${zoom === "week" ? "this week" : "this month"}` : days[shown] === today.day ? "No Distraction time yet" : "No Distraction time this Day, or none kept this far back"}</div>
    {:else if !minutes && !shownBreakdown.rows.length}
      <div class="row none empty">{zoom !== "day" ? `Nothing earned ${zoom === "week" ? "this week" : "this month"}` : current && current.earned > 0 ? `${current.earned} earned; the hour-by-hour detail isn't kept this far back` : days[shown] === today.day ? "Nothing earned yet" : "Nothing earned this Day"}</div>
    {/if}
    </div>
    </div>
    <!-- Stays at the bottom of the box, however long the list is. -->
    {#if measureless}<p class="foot">Minutes need usage access on this device: turn it on in Rules, under Protection.</p>{/if}
  </div>
  {/if}
  </div>
</TrendCard>
{#if sheet && standings[sheet.pkg]}
  <AppSheet pkg={sheet.pkg} standing={standings[sheet.pkg]} day={sheet.day} span={sheet.span} today={today.day} {blocklists} morning={hhmm(morning)} onclose={() => (sheet = null)} />
{/if}

<style>
  .keyline { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; }
  .keyline > :global(.legend) { flex: none; }
  .sum { flex: 1 0 22ch; min-height: 1lh; text-align: right; font-size: 12px; color: var(--muted); }
  .sum b { color: var(--ink); }
  /* An app: its color, name, time, and where it stands, over a thin line for
     its share of the longest one's time, which leaves a long name its room
     and stops short of Block. */
  .app { position: relative; display: grid; grid-template-columns: 12px minmax(0, 1fr) auto 64px; align-items: center; column-gap: 10px; min-height: 40px; padding: 0; border: 0; background: none; color: var(--ink-soft); font: inherit; text-align: left; cursor: pointer; }
  .app:focus-visible { outline-offset: -2px; border-radius: 6px; }
  .app b { text-align: right; font-weight: 500; color: var(--ink); white-space: nowrap; }
  .share { position: absolute; left: 22px; right: 74px; bottom: 3px; height: 3px; border-radius: 3px; background: var(--line); }
  .share i { display: block; height: 100%; min-width: 3px; border-radius: 3px; }
  .tag { text-align: right; font-size: 12px; color: var(--muted); }
  .block { display: grid; place-items: center; height: 30px; border: 1px solid var(--line-strong); border-radius: 10px; background: var(--surface); color: var(--ink); font-size: 12px; font-weight: 700; }
  /* Clipped to its own box while it zooms in: Android's WebView kept the
     scroller's clip at the unscaled size, so a few pixels of the page before
     showed at the left edge as the view grew or shrank into place. This clip
     scales with the view. */
  .viewport { position: relative; transform-origin: 50% 100%; clip-path: inset(0); }
  /* After a zoom change, the bars on screen rise from the axis one after another. */
  /* Only the page in view plays it: animating every page's bars put them on
     their own layers, and Android's WebView let the page before flicker
     in at the left edge. */
  .entering .here .bar { animation: rise var(--t-move) var(--ease-out) both; animation-delay: calc(var(--i, 0) * var(--t-cascade)); transform-origin: 50% 100%; }
  @keyframes rise { from { transform: scaleY(0); } }
  .col.future { cursor: default; }
  .n.blank { height: 11px; }
  /* Over a month's last bar, "4h31" would run past the card's edge. */
  .n.last { align-self: flex-end; }
  /* .axis.periodaxis, two classes deep like .axis.hours, so the grid (one
     column a Day, as the bars) outranks the plain .axis row further down. */
  .axis.periodaxis { display: grid; justify-content: stretch; }
  .periodaxis span { text-align: center; white-space: nowrap; }
  .periodaxis span.today { color: var(--ink); font-weight: 700; }
  /* One Day per screen width, snapping, with no scrollbar: the arrows and
     the header say where you are. */
  /* No overscroll containment: past the newest (or oldest) page, a further
     swipe moves the tablet's strip of cards instead. */
  .days { display: flex; overflow-x: auto; scroll-snap-type: x mandatory; }
  /* Each page clips its own drawing, so nothing from a neighbour shows, and
     keeps clear space at both sides: at a fractional pixel density (the
     tablet's 1.75) a page can sit a pixel off, and the Unlock outline, which
     reaches 2 px past its bar, showed as a sliver of the page before. The
     3 px each side is wider than that outline's reach plus the pixel. */
  .day { contain: paint; box-sizing: border-box; padding-inline: 3px; flex: 0 0 100%; scroll-snap-align: start; display: flex; flex-direction: column; gap: 12px; }
  .chart { display: grid; grid-template-columns: repeat(24, minmax(0, 1fr)); gap: 4px; align-items: end; border-bottom: 1px solid var(--line-strong); }
  /* Bars, dots, and hours leave a gutter on the left for the tick numbers. */
  .chart, .dots, .axis { margin-left: 16px; }
  .chart { position: relative; }
  /* Tick lines sit behind the bars (the columns come later and are positioned). */
  .tick { position: absolute; left: -16px; right: 0; border-top: 1px dashed var(--line); pointer-events: none; }
  .tick span { position: absolute; left: 0; bottom: -5px; font-size: var(--axis-size); line-height: 1; color: var(--faint); background: var(--surface); padding-right: 3px; }
  .col {
    position: relative; display: flex; flex-direction: column; justify-content: flex-end; align-items: stretch; gap: 3px;
    height: 100%; min-width: 0; padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer;
    transition: opacity var(--t-base) ease, var(--press);
  }
  .col.faded { opacity: .3; }
  .col.picked .n { color: var(--ink); font-weight: 700; }
  .col:focus-visible { border-radius: 4px; }
  /* A count is often wider than its column (two digits on the phone), so it
     centers on the column and sits over the Unlock outlines, with a halo in
     the card's colour that breaks the outline's lines where they cross it. */
  .n {
    position: relative; z-index: 3; align-self: center; white-space: nowrap;
    font-size: 10px; line-height: 11px; text-align: center; color: var(--muted);
    text-shadow: -1px 0 var(--surface), 1px 0 var(--surface), 0 -1px var(--surface), 0 1px var(--surface),
      -1px -1px var(--surface), 1px -1px var(--surface), -1px 1px var(--surface), 1px 1px var(--surface);
  }
  /* A bar grows to its new height, and its segments to their new shares, when an hour earns. */
  /* Distraction time: the minutes Unlocks allowed, as a salmon outline (Unlocks' colour everywhere)
     drawn over the bar, so time used past it shows above its top edge. */
  .allow { position: absolute; z-index: 2; left: -2px; right: -2px; bottom: 0; border: 1.5px solid var(--spend); border-top-width: 2.5px; border-bottom: 0; border-radius: 5px 5px 0 0; pointer-events: none; }
  /* Each segment has its own height (stackOf, in --h), stacked upward, and the bar is
     their sum, not theme.css's thin progress .bar's 6 px. */
  .bar { position: relative; display: flex; flex-direction: column-reverse; gap: 1px; height: auto; border-radius: 4px 4px 2px 2px; overflow: hidden; }
  .bar i { flex: none; height: var(--h); transition: height var(--t-move) var(--ease-out-cubic); }
  /* Pages out of view change at once: animating them too cost Android's WebView frames for nothing seen. */
  .day:not(.here) .bar i { transition: none; }
  .fitting .bar i { transition: none; }
  /* Hours Voucher wasn't watching (a device was silent): hatched, so a low bar there reads as unknown, not as none. */
  .col.silent::after { content: ""; position: absolute; z-index: -1; inset: 0 0 0 0; border-radius: 4px; background: repeating-linear-gradient(135deg, var(--hatch) 0 3px, transparent 3px 7px); pointer-events: none; }
  /* The night asleep: a faint sleep-coloured band behind the bars from
     bedtime to wake-up, to the minute, with a solid top edge (Curfew's band
     fills whole hours and has none). Its key in the list matches. */
  .day { --g: 4px; }
  .tall .day { --g: 6px; }
  .asleep, .sleepmark { background: var(--sleep-band); box-shadow: inset 0 2px 0 var(--sleep); }
  .asleep { position: absolute; z-index: -1; bottom: 0; pointer-events: none; }
  .sleepmark { display: block; width: 10px; height: 10px; border-radius: 2px; }
  /* Calendar events: a thin lane under the baseline, a bar per busy stretch. */
  .events { position: absolute; left: 0; right: 0; top: calc(100% + 4px); height: 4px; pointer-events: none; }
  .events i, .eventmark { position: absolute; top: 0; bottom: 0; border-radius: 2px; background: var(--calendar); }
  /* The current time on today's page: a thin line from the top of the plot to
     the baseline, behind the bars and their counts as the night's band is. */
  .now { position: absolute; z-index: -1; bottom: 0; width: 1.5px; margin-left: -0.75px; background: var(--now); pointer-events: none; }
  .eventmark { position: static; display: block; width: 12px; height: 4px; }
  .silentmark { display: block; width: 10px; height: 10px; border-radius: 3px; background: repeating-linear-gradient(135deg, var(--hatch-key) 0 2px, transparent 2px 4px); }
  /* The Markers' lane across the top of the chart, in the plot's columns: the
     chart's top padding, so the bars, their counts, and the top tick sit under it. */
  .lane { position: absolute; top: 0; left: 0; right: 0; display: grid; grid-template-columns: repeat(24, minmax(0, 1fr)); gap: 4px; }
  .tall .lane { gap: 6px; }
  .lane div { position: relative; min-width: 0; transition: opacity var(--t-base) ease; }
  .lane div.faded { opacity: .3; }
  /* A Marker: a short flag centered over its column, in the Marker colour. It
     narrows to its column and gap, less 3 px, so a month's narrow columns on a
     phone show a row of separate flags rather than one run together. */
  .flag { position: absolute; z-index: 3; top: 0; left: 50%; width: min(9px, 100% + var(--g) - 3px); height: 14px; transform: translateX(-50%); pointer-events: none; }
  .flag::before { content: ""; position: absolute; top: 0; bottom: 0; left: 0; width: 2px; border-radius: 1px; background: var(--marker); }
  /* The notched flag of every Marker (the button, the Log, the keys). */
  .flag::after { content: ""; position: absolute; top: 0; left: 2px; right: 0; height: 6px; background: var(--marker); clip-path: polygon(0 0, 100% 0, 72% 50%, 100% 100%, 0 100%); }
  /* Curfew's hours: a night-coloured band behind the bars, across the gaps between them too. */
  .col.night::before { content: ""; position: absolute; z-index: -1; top: 0; bottom: 0; left: calc(var(--gap, 4px) / -2); right: calc(var(--gap, 4px) / -2); background: var(--night-band); pointer-events: none; }
  .tall .col.night::before { --gap: 6px; }
  /* Except past the chart's own ends, so the band stops where the sleep band does. */
  .col.night:first-of-type::before { left: 0; }
  .col.night:last-of-type::before { right: 0; }
  .dots { display: grid; grid-template-columns: repeat(24, minmax(0, 1fr)); gap: 4px; height: 10px; }
  .dots div { display: flex; justify-content: center; align-items: center; gap: 2px; min-width: 0; }
  /* A week's or month's star or triangle narrows to its column and gap, so neighbours stay apart. */
  .period .dots :global(.marker) { max-width: calc(100% + var(--g) - 2px); height: auto; }
  /* Distraction time's Day: an hour's triangle over its count, which fits a phone's column where side by side ran into the next hour's. */
  .dots.stack div { flex-direction: column; gap: 1px; }
  /* How many were torn, beside the triangle (alone in a month's narrow columns). */
  .tn { font-size: 9px; line-height: 1; font-weight: 700; color: var(--ink); }
  .tall .tn { font-size: 10px; }
  .col.goal .n { color: var(--goal); font-weight: 700; }
  .row.goalrow b { color: var(--goal); }
  .row.goalrow.zero b { color: var(--muted); }
  .axis { display: flex; justify-content: space-between; font-size: var(--axis-size); color: var(--faint); }
  /* The picked hour's (or the whole Day's) count per source; it doubles as
     the colour key, since it names every colour on screen. */
  .legend { display: flex; flex-direction: column; padding: 4px 12px; border-radius: 12px; background: var(--raised); font-size: 13px; color: var(--ink-soft); }
  .lframe { position: relative; display: flex; flex-direction: column; }
  .list { position: relative; display: flex; flex-direction: column; }
  .row { display: grid; grid-template-columns: 12px minmax(0, 1fr) auto; align-items: center; column-gap: 10px; min-height: 30px; border-top: 1px solid var(--well); }
  .row.head { grid-template-columns: minmax(0, 1fr) auto; column-gap: 10px; border-top: 0; font-size: 11px; color: var(--muted); }
  .row b { font-weight: 500; color: var(--ink); font-variant-numeric: tabular-nums; }
  .row.zero { color: var(--muted); } .row.zero b { color: var(--muted); }
  .row .connect { border: 0; padding: 0; background: none; color: var(--voucher); font: inherit; font-weight: 600; }
  .when { color: var(--muted); }
  /* An empty list: the shared .empty look (theme.css), in the row's place. */
  .row.none { display: block; padding: 6px 0; }
  /* The shared .foot (theme.css), with a little room under it in the box. */
  .foot { padding: 10px 0 6px; }
  .mk { display: flex; align-items: center; }
  .walkmark { flex: none; display: block; }
  .row.zero .mk { opacity: .35; }
  /* The tile's own gap (theme.css .tile), and more on a tall card. */
  .body { display: flex; flex-direction: column; gap: 12px; }
  .tall { gap: 14px; }
  /* On the tablet the card fills the column above the history grid, so the
     grid stays put level with the next column; the list scrolls inside
     whatever room is left, with its heading row pinned. */
  .tall { flex: 1; min-height: 0; }
  .tall .days, .tall .viewport { flex: none; }
  .tall .legend { flex: 1; min-height: 96px; }
  .tall .lframe { flex: 1; min-height: 0; }
  .tall .list { flex: 1; min-height: 0; }
  .tall .foot { flex: none; }
  .tall .row.head { flex: none; }
  .tall .chart, .tall .dots { gap: 6px; }
  .tall .day { gap: 14px; }
  .tall .dots { height: 18px; }
  .dots.stack { height: 22px; }
  .tall .n { font-size: 11px; }
  /* On a phone: the tile's usual padding and gap (theme.css), and closer
     spacing around the chart, so a shorter screen still leaves the list its
     four and a half rows, and a taller one gives the chart the height. */
  @media (max-width: 520px) {
    .tall { gap: 12px; }
    .tall .day { gap: 8px; }
    .tall .dots { height: 12px; }
    .tall .dots.stack { height: 22px; }
  }
</style>
