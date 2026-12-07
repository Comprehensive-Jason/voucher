<script lang="ts">
  // The Loosenings waiting for the morning: one gold card whether one change
  // waits or several, with Cancel for one and a Review sheet for several.
  // Rules shows it among its notices; the tablet's Today column shows it at
  // its foot, so a waiting change is in view every time the tablet is. It
  // asks the Ledger itself, again whenever Rules change and on Today's poll.
  import { shownByNotice } from "$core/health.svelte";
  import { onMount } from "svelte";
  import { sheet } from "$core/sheet.svelte";
  import { ledger, RULES_CHANGED, sameAnswer, statusNow } from "$core/api";
  import Sheet from "$core/components/Sheet.svelte";
  import { describe, hhmm, until } from "../rules";
  import { clock } from "$core/time";
  import { POLL_MS } from "../live.svelte";
  import type { Status } from "$core/types";
  import { reveal } from "$core/motion";
  import { actionFailed } from "$core/toast.svelte";

  let { axis = "y" }: { axis?: "x" | "y" } = $props();

  let status = $state<Status | null>(statusNow());
  let error = $state<string | null>(null);

  async function load() {
    try { { const s = await ledger<Status>("GET", "/status"); if (!sameAnswer(s, status)) status = s; } error = null; } catch (e) { error = String(e); }
  }
  /** Cancels one waiting change, named with its place and itself, so the
   *  Ledger cancels only that one (it says no if the queue has moved on);
   *  true if it took it. */
  async function cancel(index: number, change: Status["pending"][number][0]): Promise<boolean> {
    try {
      status = await ledger<Status>("POST", `/cancel?index=${index}`, change);
      window.dispatchEvent(new Event(RULES_CHANGED));
      return true;
    } catch (e) {
      // A 409 here is the Ledger saying that change has moved or gone.
      const moved = /Refused by the Ledger|isn't waiting there/.test(String(e));
      actionFailed(e, moved ? "The waiting changes moved. Review them and try again." : "Couldn't cancel: the Ledger said no.");
      await load();
      return false;
    }
  }

  // The Review list is a snapshot taken when it opens: cancelling one greys
  // its card in place instead of removing it, so nothing moves under a
  // finger. It reflows only when closed and opened again.
  let reviewing = $state(false);
  let reviewList = $state<Status["pending"]>([]);
  let cancelled = $state<boolean[]>([]);
  function openReview() {
    reviewList = [...(status?.pending ?? [])];
    cancelled = reviewList.map(() => false);
    reviewing = true;
  }
  /** Cancels one listed change, wherever it now sits among the waiting ones. */
  async function cancelListed(j: number) {
    const want = JSON.stringify(reviewList[j]);
    const index = status?.pending.findIndex((p) => JSON.stringify(p) === want) ?? -1;
    if (index < 0) { cancelled[j] = true; return; }
    if (await cancel(index, reviewList[j][0])) cancelled[j] = true;
  }
  async function cancelAll() {
    for (let j = 0; j < reviewList.length; j++) if (!cancelled[j]) await cancelListed(j);
  }

  /** The soonest a waiting change applies: a Daily goal waits for Curfew's
   *  end rather than the morning boundary. */
  const soonest = (list: Status["pending"]) => list.reduce((a, [, at]) => (Date.parse(at) < Date.parse(a) ? at : a), list[0][1]);

  onMount(() => {
    // Fresh answers once a page sliding in has landed ($core/sheet.svelte.ts).
    const cancel = sheet.afterSlide(load);
    // At the morning boundary the changes apply, and the card goes. Rules'
    // panels hear of it too, so they show the new values.
    const poll = setInterval(async () => {
      const before = status?.settings;
      await load();
      if (before && status && !sameAnswer(before, status.settings)) window.dispatchEvent(new Event(RULES_CHANGED));
    }, POLL_MS);
    window.addEventListener(RULES_CHANGED, load);
    return () => { cancel(); clearInterval(poll); window.removeEventListener(RULES_CHANGED, load); };
  });
</script>

{#if error && !shownByNotice(error)}<p class="error">{error}</p>{/if}
{#if status}
  {@const s = status.settings}
  {#if status.pending.length}
    <div class="notice" transition:reveal={{ axis }}>
      <div class="ntext">
        <span class="cap">Waiting for {clock(soonest(status.pending), s.time_zone)}, {until(soonest(status.pending))}</span>
        <span>{status.pending.length === 1 ? describe(status.pending[0], s) : `${status.pending.length} Loosenings`}</span>
      </div>
      {#if status.pending.length === 1}
        <button class="btn small" onclick={() => cancel(0, status!.pending[0][0])}>Cancel</button>
      {:else}
        <button class="btn small" onclick={openReview}>Review</button>
      {/if}
    </div>
  {/if}
  {#if reviewing}
    {@const left = cancelled.filter((c) => !c).length}
    <Sheet onclose={() => (reviewing = false)} label="waiting-title">
      <div class="shead">
        <div class="stitle"><h2 id="waiting-title">Loosenings</h2><span class="cap">Waiting for {reviewList.length ? `${clock(soonest(reviewList), s.time_zone)}, ${until(soonest(reviewList))}` : hhmm(s.morning_boundary)}</span></div>
        <div class="sactions">
          {#if left > 1}<button class="btn small" onclick={cancelAll}>Cancel all {left}</button>{/if}
          <button class="btn small primary" onclick={() => (reviewing = false)}>Done</button>
        </div>
      </div>
      <div class="plist">
        {#each reviewList as p, j (j)}
          <div class="pcard" class:gone={cancelled[j]}>
            <span class="pdesc">{describe(p, s)}</span>
            {#if cancelled[j]}<span class="cap gonelabel">Cancelled</span>{:else}<button class="btn small" onclick={() => cancelListed(j)}>Cancel</button>{/if}
          </div>
        {/each}
      </div>
    </Sheet>
  {/if}
{/if}

<style>
  .shead { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; }
  .stitle { display: flex; flex-direction: column; gap: 4px; }
  .stitle h2 { margin: 0; font-size: 18px; }
  .sactions { display: flex; gap: 8px; }
  /* Cards across the sheet's width: one column on a phone, several on a tablet. */
  .plist { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 260px), 1fr)); gap: 10px; }
  .pcard { min-height: 64px; border-radius: 14px; background: var(--goal-bg); border: 1px solid var(--goal-line); padding: 10px 10px 10px 14px; display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 14px; }
  .pcard.gone { background: transparent; border-color: var(--line); color: var(--muted); }
  .pcard.gone .pdesc { text-decoration: line-through; }
  .gonelabel { color: var(--muted); padding-right: 6px; }
  .pcard .btn { flex: none; }
  .error { margin: 0; color: var(--danger-text); }
</style>
