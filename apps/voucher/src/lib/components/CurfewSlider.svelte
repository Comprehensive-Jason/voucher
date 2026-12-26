<script lang="ts">
  // Curfew's two knobs on an 18:00 to 10:00 track, in 30-minute steps.
  // Widening Curfew applies now; narrowing it waits for 06:00. A swipe up or
  // down that starts on the track scrolls the page and changes nothing. Each
  // knob is a slider of its own for the keyboard: the arrow keys, Home, and
  // End move it, from where a waiting change puts it if there is one. Nothing
  // is sent from here: a knob stays where it was let go (`chosen`) until the
  // page confirms it or drops it.
  let { start, end, pending = null, chosen, onpreview, onchoose }: {
    /** Minutes after midnight. */
    start: number; end: number;
    pending?: { start: number; end: number } | null;
    /** Told where the knobs are snapped to while dragging, for the label; null when let go. */
    onpreview?: (value: { start: number; end: number } | null) => void;
    /** Where each knob was let go, waiting to be confirmed; null for one not moved. */
    chosen: { start: number | null; end: number | null };
    /** Told where a knob was let go, or null when it's back where it was. */
    onchoose: (knob: "start" | "end", value: number | null) => void;
  } = $props();

  const FROM = 18 * 60, SPAN = 16 * 60, STEP = 30;
  // Position on the track: minutes since 18:00, wrapping past midnight.
  const pos = (m: number) => ((m - FROM + 1440) % 1440);
  const pct = (m: number) => (pos(m) / SPAN) * 100;

  let track: HTMLDivElement;
  let which = $state<"start" | "end" | null>(null);
  let drag = $state<{ start: number; end: number } | null>(null);
  const resting = $derived({ start: chosen.start ?? start, end: chosen.end ?? end });
  const shown = $derived(drag ?? resting);
  /** Where each knob ends up once what's chosen and what waits have applied. */
  const target = $derived({ start: chosen.start ?? pending?.start ?? start, end: chosen.end ?? pending?.end ?? end });
  /** Whether a pointer is pressed on the track, as opposed to keys moving a knob. */
  let pressed = false;

  function minutesAt(e: PointerEvent): number {
    const r = track.getBoundingClientRect();
    const p = Math.min(SPAN, Math.max(0, ((e.clientX - r.left) / r.width) * SPAN));
    return (FROM + Math.round(p / STEP) * STEP) % 1440;
  }
  function down(e: PointerEvent) {
    const m = minutesAt(e);
    // Grab whichever knob is closer.
    which = Math.abs(pos(m) - pos(resting.start)) <= Math.abs(pos(m) - pos(resting.end)) ? "start" : "end";
    track.setPointerCapture(e.pointerId);
    pressed = true;
    drag = { ...resting };
    move(e);
  }
  function move(e: PointerEvent) {
    if (!pressed || !which || !drag) return;
    const m = minutesAt(e);
    // Keep at least 30 minutes of Curfew, start before end, and before where
    // a waiting change puts the other knob too, as the keys do: crossing it
    // would leave no Curfew to send with both.
    if (which === "start" && pos(m) < pos(drag.end) && pos(m) < pos(target.end)) drag = { ...drag, start: m };
    if (which === "end" && pos(m) > pos(drag.start) && pos(m) > pos(target.start)) drag = { ...drag, end: m };
    onpreview?.(drag);
  }
  function up() {
    if (!drag || !which) return;
    const d = drag, moved = which;
    drag = null; which = null; pressed = false;
    onpreview?.(null);
    onchoose(moved, d[moved] === (moved === "start" ? start : end) || d[moved] === pending?.[moved] ? null : d[moved]);
  }
  /** The browser took the touch for scrolling: put the knobs back, change nothing. */
  function cancel() {
    if (!drag) return;
    drag = null; which = null; pressed = false;
    onpreview?.(null);
  }

  /** Where a key sends a knob, as a position on the track, before the limits. */
  const KEYS: Record<string, (p: number) => number> = {
    ArrowLeft: (p) => p - STEP, ArrowDown: (p) => p - STEP, ArrowRight: (p) => p + STEP, ArrowUp: (p) => p + STEP,
    Home: () => 0, End: () => SPAN,
  };
  function key(knob: "start" | "end", e: KeyboardEvent) {
    const to = KEYS[e.key];
    // Alt+Left and the like belong to the window, not the slider.
    if (!to || e.altKey || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    const d = drag ?? { ...resting, [knob]: target[knob] };
    // Keep at least 30 minutes of Curfew, start before end.
    const p = knob === "start" ? Math.min(pos(d.end) - STEP, pos(target.end) - STEP, Math.max(0, to(pos(d.start))))
      : Math.min(SPAN, Math.max(pos(d.start) + STEP, pos(target.start) + STEP, to(pos(d.end))));
    which = knob;
    drag = { ...d, [knob]: (FROM + p) % 1440 };
    onpreview?.(drag);
  }
  /** Chooses where the keys left the knob. Back at the current Curfew, it asks to clear what waits. */
  function keysDone() {
    if (pressed || !drag || !which) return;
    const d = drag, moved = which, from = pending ?? { start, end };
    drag = null; which = null;
    onpreview?.(null);
    onchoose(moved, d[moved] === from[moved] ? null : d[moved]);
  }
  const KNOBS = ["start", "end"] as const;
  const clock = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
</script>

<div class="track" bind:this={track} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={cancel}
  role="group" aria-label="Curfew">
  <div class="rail loose" style="left: 0; right: 0"></div>
  <div class="rail night" style="left: {pct(shown.start)}%; width: {pct(shown.end) - pct(shown.start)}%"></div>
  {#if pending}
    <div class="ghost" style="left: {pct(pending.start)}%"></div>
    <div class="ghost" style="left: {pct(pending.end)}%"></div>
  {/if}
  {#each KNOBS as knob (knob)}
    <div class="knob" style="left: {pct(shown[knob])}%" role="slider" tabindex="0"
      aria-label={knob === "start" ? "Curfew starts" : "Curfew ends"} aria-valuemin={0} aria-valuemax={SPAN}
      aria-valuenow={pos(shown[knob])} aria-valuetext={clock(shown[knob])}
      onkeydown={(e) => key(knob, e)} onkeyup={(e) => e.key in KEYS && keysDone()} onblur={keysDone}></div>
  {/each}
</div>

<style>
  /* Sideways drags are the slider's; up and down stay the page's scroll. */
  .track { position: relative; height: 28px; touch-action: pan-y; cursor: pointer; }
  .rail { position: absolute; top: 11px; height: 6px; border-radius: 3px; }
  .loose { background: repeating-linear-gradient(135deg, var(--line-strong) 0 4px, var(--well) 4px 8px); }
  .night { background: var(--night); }
  .knob { position: absolute; top: 2px; width: 24px; height: 24px; margin-left: -12px; border-radius: 50%; background: var(--ink); box-shadow: 0 0 0 4px var(--night-glow); }
  .knob:focus-visible { outline-offset: 4px; }
  .ghost { position: absolute; top: 2px; width: 22px; height: 22px; margin-left: -11px; border-radius: 50%; border: 2px dashed var(--goal); }
</style>
