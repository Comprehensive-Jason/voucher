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
  // shape, as on the tablet, with its name on a folder tab above it.
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import { LEDGER_NOTICE } from "$lib/notices";
  import { shownByNotice } from "$core/health.svelte";
  import { onMount } from "svelte";
  import { ledger, sameAnswer, statusNow } from "$core/api";
  import { wheelScroll } from "$core/wheel";
  import { deviceUsage } from "$lib/device";
  import Card from "$lib/Card.svelte";
  import CardTab from "$core/components/CardTab.svelte";
  import { ROWS } from "$core/arrangement.svelte";
  import { arrangement, PANELS } from "$lib/cards";
  import { fillSlots } from "$core/fit.svelte";
  import { phonePages } from "$core/phonepages.svelte";
  import { setCurfew } from "$core/curfew.svelte";
  import { historyDays } from "$core/time";
  import type { DaySummary, DayTotal, DeviceUsage, Status } from "$core/types";

  // Cards fill their slots (thirds of a page), as on the tablet.
  fillSlots();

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
    // Back on the page last seen here, before the first frame is drawn, so
    // the first page never shows on the way there.
    const page = Math.min(phonePages.a, phonePages.count - 1);
    if (strip) strip.scrollLeft = page * strip.clientWidth;
    phonePages.set(page, page);
    load();
    return () => { if (phonePages.go === go) phonePages.go = null; };
  });

  async function load() {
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
      error = String(e);
    }
  }
</script>

<!-- No page title: the tab bar already says Trends, so the cards get the height. -->
<main>
  {#if error}
    <!-- The Ledger's notice says what's wrong in words; any other failure shows as it is. -->
    {#if shownByNotice(error)}<div class="notice-room"><LedgerNotice {...LEDGER_NOTICE} /></div>{:else}<p class="error">{error}</p>{/if}
  {:else}
    <div class="strip" role="group" aria-label="Charts" bind:this={strip} use:wheelScroll={{ pages: true }} onscroll={onScroll} style="--rows: {ROWS}">
      {#each columns as column, i (column.join())}
        <div class="page" role="group" aria-label="Page {i + 1} of {columns.length}">
          {#each column as id (id)}
            <div class="slot" role="group" aria-label={PANELS[id].name} style="grid-row: span {arrangement.size(id)}">
              <!-- The card's name, on a tab growing out of its top edge, so naming it costs the card no height. -->
              <span class="tab"><CardTab name={PANELS[id].name} /></span>
              <Card {id} {today} {timeZone} {firstDay} {blocklists} {history} {usage} {settings} {pending} />
            </div>
          {/each}
        </div>
      {/each}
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
  .slot > :global(.card), .slot > :global(.logcard) { flex: 1; min-height: 0; overflow: hidden; }
</style>
