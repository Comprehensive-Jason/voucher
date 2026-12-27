<script lang="ts">
  // The notices that concern all of Rules: Setup never finished, Protection
  // off or partly on, a task service that needs a new token, the Loosenings waiting for the
  // morning (one card, or a Review sheet for several), the grace period
  // after setup, and on Windows a newer Voucher waiting to install. `row`
  // lays them side by side for the tablet's Rules header;
  // otherwise they stack, as on the phone's Rules and at the foot of the
  // tablet's Today column. All are the shared .notice card (theme.css).
  import { onMount } from "svelte";
  import { sheet } from "$core/sheet.svelte";
  import { sameAnswer } from "$core/api";
  import { actionFailed } from "$core/toast.svelte";
  import { fixProtection, missingProtection, protection, protectionNow } from "$lib/device";
  import GraceBanner from "./GraceBanner.svelte";
  import SetupNotice from "./SetupNotice.svelte";
  import WaitingChanges from "./WaitingChanges.svelte";
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import { LEDGER_NOTICE } from "../notices";
  import TasksNotice from "./TasksNotice.svelte";
  import UpdateNotice from "./UpdateNotice.svelte";
  import type { Protection } from "$core/types";
  import { reveal, revealFrame } from "$core/motion";
  import { POLL_MS } from "../live.svelte";
  import ScrollCue from "$core/components/ScrollCue.svelte";

  let { row = false }: { row?: boolean } = $props();
  /** Notices open out in a column, and fade in place in a row. */
  const axis = $derived(row ? "x" as const : "y" as const);
  /** The stack of notices, which scrolls when the dashboard's Today column has no room for all of them. */
  let list = $state<HTMLDivElement>();

  // Starts from the last check, so the warning is in place before Rules slides up.
  let guard = $state.raw<Protection | null>(protectionNow());
  const missing = $derived(missingProtection(guard));

  const check = () => protection().then((g) => { if (!sameAnswer(g, guard)) guard = g; });
  /** Turns the missing part on, then looks again: connecting the Windows guard
   *  waits for the administrator prompt, so its answer is ready at once. */
  let fixing = $state(false);
  async function fix(part: keyof Protection) {
    fixing = true;
    try { await fixProtection(part); } catch (e) { actionFailed(e, "That didn't work."); }
    await check();
    fixing = false;
  }

  onMount(() => {
    // Fresh answers once a page sliding in has landed ($core/sheet.svelte.ts).
    const cancel = sheet.afterSlide(check);
    // Today's column stays open for days, so look again on its poll.
    const poll = setInterval(check, POLL_MS);
    return () => { cancel(); clearInterval(poll); };
  });
</script>

<!-- Most serious first: the Ledger can't be reached, Setup never finished,
     Protection off, tasks not counting, then the grace period (everything
     applies at once), then Loosenings waiting for the morning, then a
     Windows update. -->
<div class="noticeframe" class:row use:revealFrame={row}>
<div class="notices" class:row bind:this={list}>
  <LedgerNotice {...LEDGER_NOTICE} {axis} />
  <SetupNotice {axis} />
  {#if missing}
    <div class="notice {missing.level === 'off' ? 'danger' : 'goal'}" transition:reveal={{ axis }}>
      <div class="ntext">
        <!-- A broken shield first, so the eye catches on it before reading. -->
        <span class="cap shieldline"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z" /><path d="M12.5 6.5l-2 4.5h3l-2 5" /></svg>{missing.title}</span>
        <span>{missing.text}</span>
      </div>
      {#if missing.action}<button class="btn small fix" disabled={fixing} onclick={() => missing && fix(missing.part)}>{missing.action}</button>{/if}
    </div>
  {/if}
  <TasksNotice {axis} />
  <GraceBanner {axis} />
  <WaitingChanges {axis} />
  <UpdateNotice {axis} />
</div>
{#if !row}<ScrollCue target={list} />{/if}
</div>

<style>
  /* Stacked, they keep their height; the dashboard's Today column caps it,
     and there they scroll, under "N below" (lib/Home.svelte). */
  .noticeframe { position: relative; display: flex; flex-direction: column; min-height: 0; }
  .notices { position: relative; display: flex; flex-direction: column; gap: 10px; min-height: 0; }
  .notices::-webkit-scrollbar { display: none; }
  .shieldline { display: inline-flex; align-items: center; gap: 6px; }
  .shieldline svg { flex: none; margin-block: -3px; }
  .notices:not(:has(> *)) { display: none; }
  /* The tablet header: side by side, each as wide as its share, onto a
     second row when there are more than fit at a readable width. */
  .row { flex-direction: row; flex-wrap: wrap; align-items: stretch; }
  .row > :global(*) { flex: 1 1 300px; min-width: 0; }
</style>
