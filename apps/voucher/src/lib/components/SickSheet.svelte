<script lang="ts">
  // Makes a Day a sick Day, and says what that does before it's done: the
  // Streak is kept, only so many Vouchers can be torn, and it can't be undone
  // before Curfew ends (ADR 0025). Opened from the "Sick" Marker, for today or
  // yesterday. It also shows a Day that is already one, and undoes it once
  // that's allowed.
  import { untrack } from "svelte";
  import { ledger } from "$core/api";
  import Sheet from "$core/components/Sheet.svelte";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import { SICK, clock, dayOfMoment, markSick, notes, sickMarkers } from "$core/notes.svelte";
  import { shiftDay } from "$core/time";
  import { actionFailed } from "$core/toast.svelte";
  import type { DaySummary } from "$core/types";
  import { applyNow } from "$lib/device";
  import type { Live } from "$lib/live.svelte";
  import SickSlots from "./SickSlots.svelte";
  import StreakPill from "./StreakPill.svelte";

  let { live, onclose, tone = "default" }: { live: Live; onclose: () => void; tone?: "default" | "night" } = $props();

  // The Days as they were when it opened: a new Day starting meanwhile
  // doesn't change which one is being marked.
  const today = untrack(() => live.data!.day), yesterday = shiftDay(today, -1);
  const most = untrack(() => live.data!.sickMost!);
  const curfewEnd = untrack(() => live.data!.curfewEnd);

  let days = $state.raw<Record<string, DaySummary> | null>(null);
  let chosen = $state<"today" | "yesterday">("today");
  let busy = $state(false);
  $effect(() => { untrack(load); });
  async function load() {
    const names = [today, yesterday, shiftDay(today, -2)];
    try {
      const got = await Promise.all(names.map((d) => ledger<DaySummary>("GET", `/day?date=${d}`)));
      days = Object.fromEntries(names.map((d, i) => [d, got[i]]));
    } catch (e) { actionFailed(e, "Couldn't check your Day. Tap Sick again."); onclose(); }
  }

  const day = $derived(chosen === "today" ? today : yesterday);
  const summary = $derived(days?.[day]);
  const sick = $derived(summary?.sick ?? null);
  /** Too many torn already, so it can't become one. */
  const refused = $derived(!sick && !!summary && summary.redeemed > most);
  /** The Streak it leaves alone: the one the Day before ended with. */
  const streak = $derived(days?.[shiftDay(day, -1)]?.streak ?? 0);
  const undoable = $derived(!!sick && Date.parse(sick.undo_from) <= live.now * 1000);
  const name = $derived(chosen === "today" ? "Today" : "Yesterday");
  const title = $derived(sick ? (chosen === "today" ? "Today is a sick Day" : "Yesterday was a sick Day")
    : refused ? `${name} can't be a sick Day` : `Make ${name.toLowerCase()} a sick Day?`);

  /** The Marker was added to today; for yesterday it moves there. */
  async function moveMarker() {
    if (!sickMarkers(yesterday).length) {
      // The same time yesterday; an hour either way on a night the clocks change.
      const at = [24, 23, 25].map((h) => new Date(Date.now() - h * 3_600_000).toISOString()).find((t) => dayOfMoment(t) === yesterday);
      if (at) await notes.add(SICK, at);
    }
    await dropToday();
  }
  async function dropToday() {
    if (days?.[today]?.sick) return;
    for (const m of sickMarkers(today)) await notes.remove(m.at);
  }

  async function change(to: boolean) {
    if (busy) return;
    busy = true;
    try {
      await markSick(day, to);
    } catch (e) {
      actionFailed(e, to ? `${name} couldn't be made a sick Day.` : "It's still a sick Day.");
      busy = false;
      load();
      return;
    }
    // The Day itself is marked: a Marker that doesn't follow can be fixed in the Log.
    if (chosen === "yesterday") await (to ? moveMarker() : dropToday()).catch(() => {});
    applyNow();
    live.refresh();
    onclose();
  }
</script>

{#if days && summary}
  <Sheet {onclose} {tone} label="sick-q">
    <h2 id="sick-q">{title}</h2>
    <div class="rows" class:night={tone === "night"}>
      <div class="r"><span class="l">Day</span><ZoomSwitch label="Which Day" options={[{ id: "yesterday", label: "Yesterday" }, { id: "today", label: "Today" }]} value={chosen} onchange={(id) => (chosen = id as typeof chosen)} /></div>
      {#if !refused}<div class="r"><span class="l">Streak</span><StreakPill days={streak} kept /></div>{/if}
      <div class="r">
        <span class="l">Vouchers</span><SickSlots {most} torn={summary.redeemed} />
        <span class="mono n">{refused || chosen === "yesterday" ? `${summary.redeemed} torn` : `${most - summary.redeemed} left`}</span>
      </div>
      {#if refused}
        <div class="r"><span class="l">Most on a sick Day</span><span class="mono n">{most}</span></div>
      {:else if !undoable}
        <div class="r"><span class="l">Undo</span><span class="mono n">from {sick ? clock(sick.undo_from) : curfewEnd}</span></div>
      {/if}
    </div>
    <div class="actions" class:one={refused || (sick && !undoable)}>
      {#if refused}
        <button class="btn" onclick={onclose}>Keep the Marker</button>
      {:else if !sick}
        <button class="btn ghost" onclick={onclose}>Only the Marker</button>
        <button class="btn sick" disabled={busy} onclick={() => change(true)}>Make it a sick Day</button>
      {:else if undoable}
        <button class="btn ghost" onclick={onclose}>Keep it</button>
        <button class="btn" disabled={busy} onclick={() => change(false)}>Undo the sick Day</button>
      {:else}
        <button class="btn" onclick={onclose}>Done</button>
      {/if}
    </div>
  </Sheet>
{/if}

<style>
  .rows { background: var(--raised); border-radius: 14px; padding: 4px 14px; }
  .rows.night { background: var(--night-raised); }
  .r { display: flex; align-items: center; gap: 10px; min-height: 44px; font-size: 14px; }
  .r + .r { border-top: 1px solid var(--line); }
  .night .r + .r { border-color: var(--night-voucher); }
  .l { flex: 1; color: var(--muted); }
  .night .l { color: var(--night-ink); }
  .n { font-size: 13px; white-space: nowrap; }
  .actions { display: grid; grid-template-columns: auto 1fr; gap: 10px; }
  .actions.one { grid-template-columns: 1fr; }
</style>
