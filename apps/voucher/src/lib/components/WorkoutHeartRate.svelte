<script lang="ts">
  // The Workout source's heart rate: minutes at it or more count as Workout.
  // Shown on its Sources card and on its edit page. Higher is stricter and
  // applies now; lower waits for the morning, shown under it. The page sends
  // the change, so its own note and reload follow.
  import { DEFAULT_WORKOUT_HEART_RATE } from "$core/sources";
  import { hhmm, until } from "$lib/rules";
  import type { Status } from "$core/types";

  let { status, onchange }: { status: Status; onchange: (bpm: number) => Promise<unknown> } = $props();

  const bpm = $derived(status.settings.sources.workout?.workout_heart_rate ?? DEFAULT_WORKOUT_HEART_RATE);
  /** A lower Workout heart rate waiting for the morning. */
  const waiting = $derived.by(() => {
    const hit = [...status.pending].reverse().find(([c]) => "WorkoutHeartRate" in c);
    return hit ? { bpm: Number(hit[0].WorkoutHeartRate), at: hit[1] } : null;
  });
  // The buttons step from a lower rate already waiting, so tapping − again lowers it further.
  const from = $derived(waiting?.bpm ?? bpm);

  // Each change reloads status. Step from the last tap until all those
  // replies have arrived, in order, then follow the Ledger again.
  let requested: number | null = null;
  let sending = Promise.resolve();
  function step(delta: number) {
    const next = requested = (requested ?? from) + delta;
    const send = async () => {
      try { await onchange(next); }
      finally { if (sending === queued) requested = null; }
    };
    const queued = sending.then(send, send);
    sending = queued;
  }
</script>

<div class="hr">
  <span class="hrlabel">Workout heart rate</span>
  <button class="iconbtn small" aria-label="Lower Workout heart rate" onclick={() => step(-1)}>−</button>
  <span class="mono hrval">{bpm}</span>
  <button class="iconbtn small" aria-label="Higher Workout heart rate" onclick={() => step(1)}>+</button>
</div>
{#if waiting}
  <div class="waiting">Workout heart rate {waiting.bpm} at {hhmm(status.settings.morning_boundary)}, {until(waiting.at)}</div>
{/if}

<style>
  .hr { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  .hrlabel { flex: 1; color: var(--muted); }
  .hrval { min-width: 36px; text-align: center; font-weight: 700; }
  .hr .iconbtn { font: 700 16px var(--font); }
  .waiting { font-size: 12px; color: var(--goal); }
</style>
