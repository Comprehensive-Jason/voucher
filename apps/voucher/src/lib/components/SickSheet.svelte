<script lang="ts">
  // Makes a Day a sick Day, and says what that does before it's done: the
  // Streak is kept, only so many Vouchers can be torn, and it can't be undone
  // before Curfew ends (ADR 0025). Opened from the "Sick" Marker, for today or
  // yesterday. It also shows a Day that is already one; the Log undoes it.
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
  import SheetRows from "./SheetRows.svelte";
  import SickSlots from "./SickSlots.svelte";
  import StreakPill from "./StreakPill.svelte";

  let { live, marker, onclose, tone = "default" }: {
    live: Live;
    /** The "Sick" Marker the tap that opened this added to today, if it added one. */
    marker?: string;
    onclose: () => void;
    tone?: "default" | "night";
  } = $props();

  // The time and the Days as they were when it opened: a new Day starting
  // meanwhile doesn't change which one is being marked.
  const opened = Date.now();
  const today = untrack(() => live.data!.day), yesterday = shiftDay(today, -1);
  const curfewEnd = untrack(() => live.data!.curfewEnd);

  let days = $state.raw<Record<string, DaySummary> | null>(null);
  let day = $state(untrack(() => today));
  let busy = $state(false);
  $effect(() => { untrack(load); });
  async function load() {
    const names = [today, yesterday, shiftDay(today, -2)];
    try {
      const got = await Promise.all(names.map((d) => ledger<DaySummary>("GET", `/day?date=${d}`)));
      days = Object.fromEntries(names.map((d, i) => [d, got[i]]));
    } catch (e) { actionFailed(e, "Couldn't check your Day. Tap Sick again."); onclose(); }
  }

  const summary = $derived(days?.[day]);
  /** Yesterday keeps the limit it had, whatever today's is. */
  const most = $derived(summary?.sick_most ?? live.data!.sickMost!);
  const sick = $derived(summary?.sick ?? null);
  /** Too many torn already, so it can't become one. */
  const refused = $derived(!sick && !!summary && summary.redeemed > most);
  /** The Streak it leaves alone: the one the Day before ended with. */
  const streak = $derived(days?.[shiftDay(day, -1)]?.streak ?? 0);
  /** Whether the Log would undo it by now (the Ledger's own two conditions). */
  const undoable = $derived(!!sick && Date.parse(sick.undo_from) <= live.now * 1000 && live.data!.day > sick.marked_on);
  const nameOf = (d: string) => (d === today ? "Today" : "Yesterday");
  const name = $derived(nameOf(day));
  const choices = $derived([yesterday, today].map((id) => ({ id, label: nameOf(id) })));
  const title = $derived(sick ? (day === today ? "Today is a sick Day" : `${name} was a sick Day`)
    : refused ? `${name} can't be a sick Day` : `Make ${name.toLowerCase()} a sick Day?`);

  /** The tap put the Marker on today. When it was about another Day, it goes
   *  there, or just goes if that Day has one already. */
  async function moveMarker(of: string, keep = true) {
    // Curfew's end moving meanwhile can put it on that Day by itself.
    if (of === today || (marker && dayOfMoment(marker) === of)) return;
    if (keep && of === yesterday && !sickMarkers(yesterday).length) {
      // The same time yesterday; an hour either way on a night the clocks change.
      const at = [24, 23, 25].map((h) => new Date(opened - h * 3_600_000).toISOString()).find((t) => dayOfMoment(t) === yesterday);
      if (at) await notes.add(SICK, at);
    }
    if (marker) await notes.remove(marker);
  }

  /** Closes it with the Day left as it is. */
  async function leave() {
    if (busy) return;
    busy = true;
    try { await moveMarker(day, !!marker || !sick); } catch (e) { actionFailed(e, "The Marker didn't move to yesterday."); }
    onclose();
  }

  async function mark() {
    if (busy) return;
    busy = true;
    const of = day, called = name;
    try {
      await markSick(of, true);
    } catch (e) {
      actionFailed(e, `${called} couldn't be made a sick Day.`);
      await load();
      busy = false;
      return;
    }
    // The Day itself is marked: a Marker that doesn't follow can be fixed in the Log.
    await moveMarker(of).catch(() => {});
    applyNow();
    live.refresh();
    onclose();
  }
</script>

{#if days && summary}
  <Sheet {onclose} {tone} label="sick-q">
    <h2 id="sick-q">{title}</h2>
    <SheetRows night={tone === "night"}>
      <div class="r"><span class="l">Day</span><ZoomSwitch label="Which Day" options={choices} value={day} onchange={(id) => { if (!busy) day = id; }} /></div>
      {#if !refused}<div class="r"><span class="l">Streak</span><StreakPill days={streak} kept /></div>{/if}
      <div class="r">
        <span class="l">Vouchers</span><SickSlots {most} torn={summary.redeemed} />
        <span class="mono n">{refused || day !== today ? `${summary.redeemed} torn` : `${Math.max(0, most - summary.redeemed)} left`}</span>
      </div>
      {#if refused}
        <div class="r"><span class="l">Most on a sick Day</span><span class="mono n">{most}</span></div>
      {:else}
        <div class="r"><span class="l">Undo</span><span class="n" class:mono={!undoable}>{undoable ? "in the Log" : `after ${sick ? clock(sick.undo_from) : curfewEnd}`}</span></div>
      {/if}
    </SheetRows>
    <div class="actions" class:one={refused || sick}>
      {#if refused}
        <button class="btn" disabled={busy} onclick={leave}>Keep the Marker</button>
      {:else if !sick}
        <button class="btn ghost" disabled={busy} onclick={leave}>Only the Marker</button>
        <button class="btn sick" disabled={busy} onclick={mark}>Make it a sick Day</button>
      {:else}
        <button class="btn" disabled={busy} onclick={leave}>Done</button>
      {/if}
    </div>
  </Sheet>
{/if}

<style>
  .actions { display: grid; grid-template-columns: auto 1fr; gap: 10px; }
  .actions.one { grid-template-columns: 1fr; }
</style>
