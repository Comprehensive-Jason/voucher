<script lang="ts" module>
  import type { DayTotal as Kept, DeviceUsage as KeptUsage } from "$core/types";
  /** What Trends last drew, so opening it again draws at once (then
   *  refreshes) instead of empty cards that fill in a moment later. */
  const kept: { history: Kept[] | null; usage: KeptUsage | null } = { history: null, usage: null };
</script>

<script lang="ts">
  // The phone's Trends: the tablet's cards and the Log, in the tablet's
  // arrangement ($core/arrangement.svelte.ts), one column of three thirds per
  // page. Pages are the phone's full width and swipe sideways one at a
  // time; the tab bar's Trends tab turns into the page selector meanwhile
  // (phonepages.svelte.ts). Each card fills its slot and redraws to its
  // shape, as on the tablet, with its name on a folder tab above it and its
  // date switcher or switches in the strip beside the tab.
  //
  // Arranging: hold a card's name (or its heading), or swipe past the last
  // page to Arrange, and the pages give way to a list of the cards to move,
  // resize, and hide (PhoneArrange). The arrangement is the phone's own.
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import { LEDGER_NOTICE } from "$lib/notices";
  import { health, shownByNotice } from "$core/health.svelte";
  import { onMount, tick } from "svelte";
  import { ledger, LEDGER_CHANGED, RULES_CHANGED, sameAnswer, statusNow } from "$core/api";
  import { Live, POLL_MS } from "$lib/live.svelte";
  import { wheelScroll } from "$core/wheel";
  import { deviceUsage } from "$lib/device";
  import Card from "$lib/Card.svelte";
  import CardTab from "$core/components/CardTab.svelte";
  import AppTabs from "$lib/components/AppTabs.svelte";
  import PhoneArrange from "$core/components/PhoneArrange.svelte";
  import { ABOUT } from "$lib/about";
  import { ROWS } from "$core/arrangement.svelte";
  import { arrangement, PANELS } from "$lib/cards";
  import { fillSlots } from "$core/fit.svelte";
  import { headsInStrips } from "$core/headstrip";
  import { phonePages } from "$core/phonepages.svelte";
  import { pageTurner } from "$core/pageturn";
  import { setCurfew } from "$core/curfew.svelte";
  import { historyDays } from "$core/time";
  import type { DaySummary, DayTotal, DeviceUsage, Status } from "$core/types";

  // Cards fill their slots (thirds of a page), as on the tablet.
  fillSlots();
  headsInStrips();

  // Drawn from the last status any screen fetched and the history Trends
  // last drew, when there are both; otherwise the cards wait for both, so
  // each draws once rather than empty and then again with the history.
  const status0 = kept.history ? statusNow() : null;
  let status = $state.raw<Status | null>(status0);
  let history = $state.raw<DayTotal[]>(status0 ? kept.history! : []);
  let usage = $state<DeviceUsage | null>(kept.usage);
  let error = $state<string | null>(null);
  const today = $derived<DaySummary | null>(status?.today ?? null);
  const timeZone = $derived(status?.settings.time_zone ?? "UTC");
  const firstDay = $derived(status?.first_day);
  const blocklists = $derived<Status["settings"]["blocklists"]>(status?.settings.blocklists ?? {});
  const settings = $derived(status?.settings ?? null);
  const pending = $derived<Status["pending"]>(status?.pending ?? []);

  // ---- Pages ----
  // One column of the arrangement per page. A swipe stops at every page
  // (scroll-snap-stop), and the tab bar lights the page in view, or both
  // while a swipe straddles two.
  let strip = $state<HTMLDivElement>();
  const columns = $derived(arrangement.columns);
  $effect(() => { phonePages.count = Math.max(1, columns.length); });
  /** The page a tap in the tab bar is heading to; the highlight goes straight there instead of following the scroll past the pages between. */
  let heading: number | null = null;
  let landing: ReturnType<typeof setTimeout> | undefined;
  function onScroll() {
    if (!strip || !strip.clientWidth || heading !== null) return;
    const at = strip.scrollLeft / strip.clientWidth;
    const last = phonePages.count - 1;
    const a = Math.min(last, Math.floor(at + 0.04));
    phonePages.set(a, Math.min(last, Math.max(a, Math.ceil(at - 0.04))));
  }
  /** The scroll a tap started is over: back to following it. */
  function land() {
    clearTimeout(landing);
    if (heading === null) return;
    heading = null;
    onScroll();
  }
  function go(i: number) {
    if (!strip) return;
    heading = i;
    phonePages.set(i, i);
    // No scrollend comes if it was already there, or from an older WebView, so the timer lands it instead.
    clearTimeout(landing);
    landing = setTimeout(land, 1500);
    strip.scrollTo({ left: i * strip.clientWidth, behavior: "smooth" });
  }

  onMount(() => {
    phonePages.go = go;
    // Left and Right turn the pages too (the app's keyboard shortcuts).
    const stopTurns = pageTurner((way) => {
      const to = way > 0 ? phonePages.a + 1 : phonePages.b - 1;
      if (to >= 0 && to < phonePages.count) go(to);
    });
    // Back on the page last seen here, before the first frame is drawn, so
    // the first page never shows on the way there.
    const page = Math.min(phonePages.a, phonePages.count - 1);
    if (strip) strip.scrollLeft = page * strip.clientWidth;
    phonePages.set(page, page);
    // Asked again now and then, as the dashboard is, so a failed first
    // answer is tried again and a new Day shows; and at once when Voucher
    // comes back to the front, or the Ledger notice's Retry gets through.
    load();
    const poll = setInterval(load, import.meta.env.DEV ? POLL_MS : 60_000);
    const onVisible = () => document.visibilityState === "visible" && load();
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener(RULES_CHANGED, load);
    window.addEventListener(LEDGER_CHANGED, load);
    const unfollow = new Live().start();
    return () => {
      unfollow(); window.removeEventListener(LEDGER_CHANGED, load);
      clearInterval(poll); document.removeEventListener("visibilitychange", onVisible); window.removeEventListener(RULES_CHANGED, load);
      again = false;
      if (phonePages.go === go) phonePages.go = null; phonePages.arranging = false;
      stopTurns();
    };
  });

  // ---- Arranging ----
  const HOLD_MS = 450;
  /** The card held to start arranging, for the list to show first. */
  let held = $state<string | null>(null);
  let pressing: { x: number; y: number; pointer: number; timer: number } | null = null;
  /** A hold on a card's name or heading arranges; anywhere else on a card, it does the card's own thing. */
  function onPress(e: PointerEvent, id: string) {
    const target = e.target as HTMLElement;
    if (target.closest("button:not(.tab *), a, input") || !target.closest("[data-strip]")) return;
    const press = { x: e.clientX, y: e.clientY, pointer: e.pointerId, timer: 0 };
    press.timer = window.setTimeout(() => {
      pressing = null;
      navigator.vibrate?.(12);
      // The release that ends the hold isn't also a tap on what's under it.
      const stop = (ev: Event) => { ev.preventDefault(); ev.stopPropagation(); };
      window.addEventListener("click", stop, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", stop, { capture: true }), 600);
      arrange(id);
    }, HOLD_MS);
    pressing = press;
  }
  function onMove(e: PointerEvent) {
    if (pressing && e.pointerId === pressing.pointer && Math.hypot(e.clientX - pressing.x, e.clientY - pressing.y) > 10) { clearTimeout(pressing.timer); pressing = null; }
  }
  function onRelease(e: PointerEvent) {
    if (pressing && e.pointerId === pressing.pointer) { clearTimeout(pressing.timer); pressing = null; }
  }
  function arrange(id: string | null) {
    held = id;
    phonePages.arranging = true;
  }
  /** Back to the pages, on the page the held card is on now (or the first). */
  async function done() {
    phonePages.arranging = false;
    const page = Math.max(0, columns.findIndex((c) => held !== null && c.includes(held as never)));
    held = null;
    await tick();
    if (strip) strip.scrollLeft = page * strip.clientWidth;
    phonePages.set(page, page);
  }

  // One load at a time: one asked while another is on its way (a poll, a
  // return to the app) runs once that one is done. So an older answer can't
  // put back an earlier Day or clear a newer failure, and a slow Ledger
  // still gets each load through to the cards.
  let loading = false;
  let again = false;
  async function load() {
    if (loading) { again = true; return; }
    loading = true;
    try { await loadOnce(); } finally {
      loading = false;
      if (again) { again = false; load(); }
    }
  }
  async function loadOnce() {
    try {
      const s = await ledger<Status>("GET", "/status");
      const h = await ledger<DayTotal[]>("GET", `/history?days=${historyDays(s.today.day, s.first_day)}`);
      const u = await deviceUsage();
      setCurfew(s.settings.curfew_start, s.settings.curfew_end);
      // An answer that hasn't changed keeps what's drawn, so the cards don't redraw for nothing.
      if (!sameAnswer(s, status)) status = s;
      if (!sameAnswer(h, history)) history = kept.history = h;
      if (!sameAnswer(u, usage)) usage = kept.usage = u;
      error = null;
    } catch (e) {
      // Cards already drawn stay through a failed poll, as on the tablet's
      // dashboard; only a first load with nothing drawn shows the error here.
      // The Ledger's notice still shows above them.
      if (!status) error = String(e);
    }
  }
</script>

<!-- No page title: the tab bar already says Trends, so the cards get the height. -->
<main>
  {#if error}
    <!-- The Ledger's notice says what's wrong in words; any other failure shows as it is. -->
    {#if shownByNotice(error) && health.problem}<div class="notice-room"><LedgerNotice {...LEDGER_NOTICE} /></div>{:else}<p class="error">{error}</p>{/if}
  {:else if phonePages.arranging}
    <PhoneArrange about={ABOUT} focus={held} ondone={done} />
  {:else}
    <div class="notice-room"><LedgerNotice {...LEDGER_NOTICE} /></div>
    <div class="strip" role="group" aria-label="Charts" data-page-strip bind:this={strip} use:wheelScroll={{ pages: true }} onscroll={onScroll} onscrollend={land} style="--rows: {ROWS}"
      onpointermove={onMove} onpointerup={onRelease} onpointercancel={onRelease}>
      {#each columns as column, i (column.join())}
        <div class="page" role="group" aria-label="Page {i + 1} of {columns.length}">
          {#each column as id (id)}
            <div class="slot" data-slot role="group" aria-label={PANELS[id].name} style="grid-row: span {arrangement.size(id)}" onpointerdown={(e) => onPress(e, id)}>
              <!-- The card's name, on a tab growing out of its top edge, and beside it a strip, as of the folder's back, that the card's heading moves into. So neither costs the card a row. -->
              <div class="top" data-strip>
                <span class="tab">{#if id === "distraction"}<AppTabs />{:else}<CardTab name={PANELS[id].tab ?? PANELS[id].name} tall />{/if}</span>
              </div>
              <Card {id} {today} {timeZone} {firstDay} {blocklists} {history} {usage} {settings} {pending} tabbed />
            </div>
          {/each}
        </div>
      {/each}
      <!-- Past the last page, a strip's width of room to Arrange, as the tablet offers on its last page. -->
      <div class="arrangeend">
        <button class="arrangepill" onclick={() => arrange(null)}>
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="9" rx="2" /><rect x="14" y="3" width="7" height="5" rx="2" /><rect x="14" y="12" width="7" height="9" rx="2" /><rect x="3" y="16" width="7" height="5" rx="2" /></svg>
          Arrange
        </button>
      </div>
    </div>
  {/if}
</main>

<style>
  /* The whole height above the tab bar. */
  main { height: 100%; display: flex; flex-direction: column; padding-top: env(safe-area-inset-top); }
  .error { margin: 20px; color: var(--goal); }
  /* The cards' side margins, so the notice doesn't run to the screen's edges. */
  .notice-room { padding: 12px 16px; }
  /* Nothing to say: no room. */
  .notice-room:empty { display: none; }
  .strip { flex: 1; min-height: 0; display: flex; overflow-x: auto; overflow-y: hidden; overscroll-behavior-x: contain; scroll-snap-type: x mandatory; scrollbar-width: none; }
  .strip::-webkit-scrollbar { display: none; }
  /* A page: the phone's full width, three equal thirds, stopping one at a
     time. On a phone the thirds share the height and the page never scrolls
     up and down; each card redraws to its third. Only a window shorter than
     any phone (Windows' at its smallest) keeps a floor under each third and
     scrolls instead, since there a third would be too short to read. */
  .page { --gap: 14px; flex: 0 0 100%; min-width: 0; display: grid; grid-template-rows: repeat(var(--rows), minmax(0, 1fr)); gap: var(--gap); padding: 12px 16px; scroll-snap-align: start; scroll-snap-stop: always; overflow: hidden; }
  @media (max-height: 700px) {
    .page { grid-template-rows: repeat(var(--rows), minmax(236px, 1fr)); overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; }
    .page::-webkit-scrollbar { display: none; }
  }
  /* Room at the top of each slot for its card's folder tab (CardTab) and the strip beside it. */
  .slot { position: relative; display: flex; flex-direction: column; min-height: 0; min-width: 0; padding-top: 30px; }
  .slot > :global(.tile) { border-top-left-radius: 0; border-top-right-radius: 0; }
  /* The strip's bottom line is the card's top border. Its left end is under the tab. */
  .top { position: absolute; z-index: 1; inset: 0 0 auto; height: 31px; display: flex; align-items: center; }
  .top::before { content: ""; position: absolute; z-index: -1; inset: 0 0 0 8px; box-sizing: border-box; border: 1px solid var(--line); border-radius: 10px 18px 0 0; background: var(--ground); }
  .tab { flex: none; }
  /* The name and heading are for holding, so a hold there doesn't select text or open the browser's menu. */
  .top { user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; }
  .arrangeend { flex: 0 0 auto; display: flex; align-items: center; padding: 0 16px 0 0; scroll-snap-align: end; }
  .arrangepill { height: 40px; padding: 0 16px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); color: var(--muted); font: 700 13px var(--font); display: flex; align-items: center; gap: 7px; cursor: pointer; }
  .slot > :global(.card), .slot > :global(.logcard) { flex: 1; min-height: 0; overflow: hidden; }
</style>
