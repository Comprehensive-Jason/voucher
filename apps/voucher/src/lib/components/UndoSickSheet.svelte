<script lang="ts">
  // Makes a past sick Day an ordinary one again, from the Log (ADR 0025). It
  // shows what that does to the Streak first: the Day's goal decides it again.
  import Sheet from "$core/components/Sheet.svelte";
  import { markSick, notes, saysSick } from "$core/notes.svelte";
  import { actionFailed } from "$core/toast.svelte";
  import type { DaySummary } from "$core/types";
  import SheetRows from "./SheetRows.svelte";
  import StreakPill from "./StreakPill.svelte";

  let { day, name, onclose, onundone }: {
    day: DaySummary;
    /** The Day as the Log's title has it: "Yesterday", "Fri 09-18". */
    name: string;
    onclose: () => void;
    /** Given the Day undone, since by then the Log may be asking about another. */
    onundone: (day: string) => void;
  } = $props();

  let busy = $state(false);
  /** The Streak at that Day's end once it counts again. */
  const after = $derived(day.goal_met ? day.streak + 1 : 0);

  async function undo() {
    if (busy) return;
    busy = true;
    const of = day.day;
    // The Ledger removes every hand-written Marker of a moment, so a "Sick" that
    // shares its moment with another stays.
    const written = (day.markers ?? []).filter((m) => !m.rule);
    const marks = written.filter((m) => saysSick(m) && written.every((o) => o.at !== m.at || saysSick(o)));
    try {
      await markSick(of, false);
    } catch (e) {
      actionFailed(e, "It's still a sick Day.");
      busy = false;
      return;
    }
    // Its Marker goes with it. One that stays shows in the Log, to be removed there.
    for (const m of marks) await notes.remove(m.at).catch(() => {});
    onundone(of);
  }
</script>

<Sheet {onclose} label="undo-sick-q">
  <h2 id="undo-sick-q">Undo this sick Day?</h2>
  <SheetRows>
    <div class="r"><span class="l">Day</span><span class="n">{name}</span></div>
    <div class="r"><span class="l">Earned</span><span class="mono n">{day.earned} of {day.goal}</span></div>
    <div class="r"><span class="l">Streak that Day</span><StreakPill days={after} /></div>
  </SheetRows>
  <div class="actions">
    <button class="btn ghost" disabled={busy} onclick={onclose}>Keep it</button>
    <button class="btn" disabled={busy} onclick={undo}>Undo the sick Day</button>
  </div>
</Sheet>

<style>
  .actions { display: grid; grid-template-columns: auto 1fr; gap: 10px; }
</style>
