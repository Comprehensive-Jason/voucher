<script lang="ts">
  // Today. On a phone: one column, with the tab bar below. On a wide screen:
  // the dashboard (Dashboard.svelte), with the Today column first, Rules at
  // its foot, and Voucher's cards (Card.svelte) in the strip beside it.
  import { page } from "$app/state";
  import { ledger, LEDGER_CHANGED, RULES_CHANGED, sameAnswer } from "$core/api";
  import { deviceUsage } from "$lib/device";
  import { keptNow, retrying } from "$lib/kept";
  import { Live, POLL_MS } from "$lib/live.svelte";
  import { REFRESH } from "$lib/shortcuts.svelte";
  import { wide } from "$core/wide.svelte";
  import { sheet, whenIdle } from "$core/sheet.svelte";
  import { historyDays } from "$core/time";
  import { notes } from "$core/notes.svelte";
  import { insights } from "$core/insights/store.svelte";
  import TodayColumn from "$lib/panels/TodayColumn.svelte";
  import RulesNotices from "$lib/components/RulesNotices.svelte";
  import MarkerSheet from "$core/components/MarkerSheet.svelte";
  import SickSheet from "$lib/components/SickSheet.svelte";
  import VerdictSheet from "$lib/components/VerdictSheet.svelte";
  import Dashboard from "$core/Dashboard.svelte";
  import Card from "$lib/Card.svelte";
  import { ABOUT } from "$lib/about";
  import type { PanelId } from "$lib/cards";
  import type { DayTotal, DeviceUsage, Status } from "$core/types";

  const live = new Live();
  // What the columns last showed, so coming back from Rules shows it at once.
  const kept0 = keptNow();
  let status = $state.raw<Status | null>(kept0.status);
  let history = $state.raw<DayTotal[]>(kept0.history ?? []);
  let usage = $state.raw<DeviceUsage | null>(kept0.usage);

  // The tablet's other columns refresh when the Ledger changes, and every minute.
  // An answer that hasn't changed is dropped, so the cards don't all redraw
  // (a long pause on the tablet) for nothing.
  /** The Marker button beside the status card opens the Marker choices. */
  let addingMarker = $state(false);
  /** The sick Day's sheet, over the Marker choices; not offered by a Ledger that has none. */
  let asSick = $state<{ marker?: string } | null>(null);
  const onsick = $derived(live.data?.sickMost != null ? (marker?: string) => (asSick = { marker }) : undefined);
  /** Each answer this screen last showed, to compare the next one with. */
  const shown: { status?: Status; history?: DayTotal[]; usage?: DeviceUsage | null } = {};
  /** True when `value` differs from what `key` last showed (and remembers it). */
  function changed<K extends keyof typeof shown>(key: K, value: (typeof shown)[K]) {
    if (sameAnswer(value, shown[key])) return false;
    shown[key] = value;
    return true;
  }
  /** One load at a time: asked again during one, it runs once more after. */
  let loading = false, again = false;
  async function loadWide() {
    if (loading) { again = true; return; }
    loading = true;
    await loadColumns();
    loading = false;
    if (again) { again = false; loadWide(); }
  }
  /** Asks again soon when the Ledger answered but its history didn't come. */
  const soon = retrying(loadWide);
  async function loadColumns() {
    const kept = keptNow();
    let answered = false;
    try {
      const s = await ledger<Status>("GET", "/status");
      answered = true;
      if (changed("status", s)) status = kept.status = s;
      const h = await ledger<DayTotal[]>("GET", `/history?days=${historyDays(s.today.day, s.first_day)}`);
      if (changed("history", h)) history = h;
      kept.history = history;
      soon.worked();
      const u = await deviceUsage();
      if (changed("usage", u)) usage = kept.usage = u;
      notes.refresh(); insights.refresh();
    } catch { if (answered && !kept.history) soon.failed(); /* the Today column shows the error */ }
  }

  // While Rules covers the dashboard, or slides over it or off it, the
  // dashboard holds still: no clock, no polls, so nothing on it redraws (on
  // the tablet, every redraw of the dashboard during a slide costs a frame).
  // Back on it, it asks again once the sheet has gone and the screen is idle.
  const covered = $derived(page.url.pathname !== "/");
  const still = $derived(wide.on && (covered || sheet.moving));
  // Uncovered, the clock jumps to now at once, in the first frame of the
  // slide back down (which redraws anyway), so what the sheet uncovers isn't
  // stale; it ticks again, and the Ledger is asked, once the slide is over.
  $effect(() => { if (!covered) live.now = Math.floor(Date.now() / 1000); });
  let resumed = false;
  $effect(() => {
    if (still) return;
    let stop: (() => void) | undefined;
    const cancel = resumed ? whenIdle(() => (stop = live.start())) : ((stop = live.start()), undefined);
    resumed = true;
    return () => { cancel?.(); stop?.(); };
  });
  // Ctrl+R asks again now ($lib/shortcuts), unless Rules covers this.
  $effect(() => {
    if (still) return;
    const again = () => { live.refresh(); if (wide.on) loadWide(); };
    window.addEventListener(REFRESH, again);
    return () => window.removeEventListener(REFRESH, again);
  });
  // The phone's Today shows Markers only in its Marker and Curfew sheets.
  $effect(() => {
    if (wide.on) return;
    const again = () => { notes.refresh(); };
    window.addEventListener(LEDGER_CHANGED, again);
    return () => window.removeEventListener(LEDGER_CHANGED, again);
  });
  $effect(() => {
    if (!wide.on || still) return;
    const stop = soon.start();
    const cancel = keptNow().status ? whenIdle(loadWide) : (loadWide(), undefined);
    const timer = setInterval(loadWide, import.meta.env.DEV ? POLL_MS : 60_000);
    window.addEventListener(LEDGER_CHANGED, loadWide);
    window.addEventListener(RULES_CHANGED, loadWide);
    return () => { cancel?.(); clearInterval(timer); stop(); window.removeEventListener(LEDGER_CHANGED, loadWide); window.removeEventListener(RULES_CHANGED, loadWide); };
  });
</script>

{#if wide.on}
  <Dashboard about={ABOUT}>
    {#snippet first()}
      <TodayColumn {live} wide onmarker={() => (addingMarker = true)} />
      <!-- Above the page bar, Rules' notices (Protection off, a Loosening
           waiting for the morning, the grace period): the list above gives
           them room, so nothing over them moves when they come or go. -->
      <RulesNotices />
    {/snippet}
    {#snippet footLeft()}
      <!-- Rules opens from the foot of the Today column, left of the page bar. -->
      <a class="iconbtn" href="/rules" aria-label="Rules" data-sveltekit-keepfocus>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></svg>
      </a>
    {/snippet}
    {#snippet card(id: string)}
      <Card id={id as PanelId} today={status?.today ?? null} timeZone={status?.settings.time_zone ?? "UTC"} firstDay={status?.first_day} blocklists={status?.settings.blocklists ?? {}} {history} {usage}
        settings={status?.settings ?? null} pending={status?.pending ?? []} />
    {/snippet}
  </Dashboard>
{:else}
  <main><TodayColumn {live} onmarker={() => (addingMarker = true)} /></main>
{/if}
<VerdictSheet {live} />
{#if addingMarker}<MarkerSheet onclose={() => (addingMarker = false)} sick={live.data?.sickLeft != null} {onsick} />{/if}
{#if asSick}<SickSheet {live} marker={asSick.marker} onclose={() => (asSick = null)} />{/if}

<style>
  main { height: 100%; padding: calc(24px + env(safe-area-inset-top)) 20px 12px; display: flex; flex-direction: column; gap: 18px; }
  /* Everything keeps its size (the Voucher stack has no height of its own
     to keep, so it would be squeezed under the cards below it). */
  main > :global(*) { flex: none; }
  /* On the phone too, only the list of sources scrolls, under its heading;
     everything above it stays put. On a screen too short for even a few
     rows, the list keeps its minimum and the page scrolls instead. */
  main > :global(section.next) { flex: 1 1 0; min-height: 150px; }
  /* With the page's padding, room under it for the lower pill hanging over its edge (ScrollCue). */
  main > :global(section.next .frame) { flex: 1; min-height: 0; margin-bottom: 6px; }
  main > :global(section.next .list) { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; margin: 0 -16px; padding: 4px 16px; }
  /* In the dashboard's first column everything keeps its size, but the list
     of sources takes what's left and scrolls under its fixed heading when
     it's long. It always keeps one whole row: squeezed to nothing by a third
     notice, it left its "N below" pill over that notice's title. */
  :global(.wide > .today > section.next) { flex: 1 0 auto; }
  :global(.wide > .today section.next .frame) { flex: 1 0 48px; min-height: 0; }
  /* Rules' notices keep their height up to two fifths of the column, and
     past that scroll under "N below" (RulesNotices), so the page bar stays
     in the window. Two or more also give way to the list's row above, down to
     a one-line notice's height, so one is never squeezed out of reach. */
  :global(.wide > .today > .noticeframe) { flex: none; max-height: 40%; }
  :global(.wide > .today > .noticeframe:has(.notice ~ .notice)) { flex: 0 1 auto; min-height: 58px; }
  :global(.wide > .today > .noticeframe > .notices) { overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; }
  /* 16 px of room at the sides (and 4 at the ends), so a raised row's card
     is never clipped by the scrolling edge. */
  :global(.wide > .today section.next .list) { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; margin: 0 -16px; padding: 4px 16px; }
</style>
