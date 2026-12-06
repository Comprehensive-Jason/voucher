<script lang="ts">
  // The phone's Trends: the tablet's cards and the Log, in the tablet's
  // arrangement ($core/arrangement.svelte.ts), one column of three thirds per
  // page. Pages are the phone's full width and swipe sideways one at a
  // time; the tab bar's Trends tab turns into the page selector meanwhile
  // (phonepages.svelte.ts). Each card fills its slot and redraws to its
  // shape, as on the tablet, with its name on a folder tab above it.
  //
  // Arranging: hold a card's name (or its heading), or swipe past the last
  // page to Arrange, and the pages give way to a list of the cards to move,
  // resize, and hide (PhoneArrange). The arrangement is the phone's own.
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import { LEDGER_NOTICE } from "$lib/notices";
  import { shownByNotice } from "$core/health.svelte";
  import { onMount, tick } from "svelte";
  import { ledger } from "$core/api";
  import { wheelScroll } from "$core/wheel";
  import { deviceUsage } from "$lib/device";
  import Card from "$lib/Card.svelte";
  import CardTab from "$core/components/CardTab.svelte";
  import PhoneArrange from "$core/components/PhoneArrange.svelte";
  import { ABOUT } from "$lib/about";
  import { ROWS } from "$core/arrangement.svelte";
  import { arrangement, PANELS } from "$lib/cards";
  import { fillSlots } from "$core/fit.svelte";
  import { phonePages } from "$core/phonepages.svelte";
  import { setCurfew } from "$core/curfew.svelte";
  import { historyDays } from "$core/time";
  import type { DaySummary, DayTotal, DeviceUsage, Status } from "$core/types";

  // Cards fill their slots (thirds of a page), as on the tablet.
  fillSlots();

  let today = $state<DaySummary | null>(null);
  let timeZone = $state("UTC");
  let firstDay = $state<string | undefined>();
  let history = $state<DayTotal[]>([]);
  let usage = $state<DeviceUsage | null>(null);
  let blocklists = $state<Status["settings"]["blocklists"]>({});
  let settings = $state<Status["settings"] | null>(null);
  let pending = $state<Status["pending"]>([]);
  let error = $state<string | null>(null);

  // ---- Pages ----
  // One column of the arrangement per page. A swipe stops at every page
  // (scroll-snap-stop), and the tab bar lights the page in view, or both
  // while a swipe straddles two.
  let strip = $state<HTMLDivElement>();
  const columns = $derived(arrangement.columns);
  $effect(() => { phonePages.count = Math.max(1, columns.length); });
  /** The page a tap in the tab bar is heading to; the highlight goes straight there instead of following the scroll past the pages between. */
  let heading: number | null = null;
  function onScroll() {
    if (!strip || !strip.clientWidth || heading !== null) return;
    const at = strip.scrollLeft / strip.clientWidth;
    const last = phonePages.count - 1;
    const a = Math.min(last, Math.floor(at + 0.04));
    phonePages.set(a, Math.min(last, Math.max(a, Math.ceil(at - 0.04))));
  }
  function go(i: number) {
    if (!strip) return;
    heading = i;
    phonePages.set(i, i);
    // Back to following the scroll once it lands (or soon after, if it was already there).
    const land = () => { if (heading !== i) return; heading = null; onScroll(); };
    strip.addEventListener("scrollend", land, { once: true });
    setTimeout(land, 1500);
    strip.scrollTo({ left: i * strip.clientWidth, behavior: "smooth" });
  }

  onMount(() => {
    phonePages.go = go;
    load();
    return () => { if (phonePages.go === go) phonePages.go = null; phonePages.arranging = false; };
  });

  // ---- Arranging ----
  const HOLD_MS = 450;
  /** The card held to start arranging, for the list to show first. */
  let held = $state<string | null>(null);
  let pressing: { x: number; y: number; pointer: number; timer: number } | null = null;
  /** A hold on a card's name or heading arranges; anywhere else on a card, it does the card's own thing. */
  function onPress(e: PointerEvent, id: string) {
    const target = e.target as HTMLElement;
    if (target.closest("button, a, input") || !target.closest(".cardhead, header, .tab")) return;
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

  async function load() {
    try {
      const status = await ledger<Status>("GET", "/status");
      setCurfew(status.settings.curfew_start, status.settings.curfew_end);
      blocklists = status.settings.blocklists;
      settings = status.settings;
      pending = status.pending;
      today = status.today;
      timeZone = status.settings.time_zone;
      firstDay = status.first_day;
      history = await ledger<DayTotal[]>("GET", `/history?days=${historyDays(today.day, firstDay)}`);
      usage = await deviceUsage();
      error = null;
      // Back on the page last seen here.
      await tick();
      const page = Math.min(phonePages.a, phonePages.count - 1);
      if (strip) strip.scrollLeft = page * strip.clientWidth;
      phonePages.set(page, page);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<!-- No page title: the tab bar already says Trends, so the cards get the height. -->
<main>
  {#if error}
    <!-- The Ledger's notice says what's wrong in words; any other failure shows as it is. -->
    {#if shownByNotice(error)}<div class="notice-room"><LedgerNotice {...LEDGER_NOTICE} /></div>{:else}<p class="error">{error}</p>{/if}
  {:else if phonePages.arranging}
    <PhoneArrange about={ABOUT} focus={held} ondone={done} />
  {:else}
    <div class="strip" role="group" aria-label="Charts" bind:this={strip} use:wheelScroll={{ pages: true }} onscroll={onScroll} style="--rows: {ROWS}"
      onpointermove={onMove} onpointerup={onRelease} onpointercancel={onRelease}>
      {#each columns as column, i (column.join())}
        <div class="page" role="group" aria-label="Page {i + 1} of {columns.length}">
          {#each column as id (id)}
            <div class="slot" role="group" aria-label={PANELS[id].name} style="grid-row: span {arrangement.size(id)}" onpointerdown={(e) => onPress(e, id)}>
              <!-- The card's name, on a tab growing out of its top edge, so naming it costs the card no height. -->
              <span class="tab"><CardTab name={PANELS[id].name} /></span>
              <Card {id} {today} {timeZone} {firstDay} {blocklists} {history} {usage} {settings} {pending} />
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
  .strip { flex: 1; min-height: 0; display: flex; overflow-x: auto; overflow-y: hidden; overscroll-behavior-x: contain; scroll-snap-type: x mandatory; scrollbar-width: none; }
  .strip::-webkit-scrollbar { display: none; }
  /* A page: the phone's full width, three equal thirds, stopping one at a time. */
  .page { --gap: 14px; flex: 0 0 100%; min-width: 0; display: grid; grid-template-rows: repeat(var(--rows), minmax(0, 1fr)); gap: var(--gap); padding: 12px 16px; scroll-snap-align: start; scroll-snap-stop: always; }
  /* Room at the top of each slot for its card's folder tab (CardTab), as on the tablet. */
  .slot { position: relative; display: flex; flex-direction: column; min-height: 0; min-width: 0; padding-top: 20px; }
  .slot > :global(.tile) { border-top-left-radius: 0; }
  .tab { position: absolute; z-index: 1; top: 0; left: 0; }
  /* The name and heading are for holding, so a hold there doesn't select text or open the browser's menu. */
  .slot :global(.cardhead), .tab { user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; }
  .arrangeend { flex: 0 0 auto; display: flex; align-items: center; padding: 0 16px 0 0; scroll-snap-align: end; }
  .arrangepill { height: 40px; padding: 0 16px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); color: var(--muted); font: 700 13px var(--font); display: flex; align-items: center; gap: 7px; cursor: pointer; }
  .slot > :global(.card), .slot > :global(.logcard) { flex: 1; min-height: 0; overflow: hidden; }
</style>
