<script lang="ts">
  // Curfew's two knobs on an 18:00 to 10:00 track, in 30-minute steps.
  // Widening Curfew applies now; narrowing it waits for 06:00. A swipe up or
  // down that starts on the track scrolls the page and changes nothing. Each
  // knob is a slider of its own for the keyboard: the arrow keys, Home, and
  // End move it, from where a waiting change puts it if there is one, and the
  // change is sent when the key is let go.
  let { start, end, pending = null, onpreview, onchange }: {
    /** Minutes after midnight. */
    start: number; end: number;
    pending?: { start: number; end: number } | null;
    /** Told where the knobs are snapped to while dragging, for the label; null when let go. */
    onpreview?: (value: { start: number; end: number } | null) => void;
    /** The knobs' new places, and which one was moved. */
    onchange: (start: number, end: number, moved: "start" | "end") => void;
  } = $props();

  const FROM = 18 * 60, SPAN = 16 * 60, STEP = 30;
  // Position on the track: minutes since 18:00, wrapping past midnight.
  const pos = (m: number) => ((m - FROM + 1440) % 1440);
  const pct = (m: number) => (pos(m) / SPAN) * 100;

  let track: HTMLDivElement;
  let which = $state<"start" | "end" | null>(null);
  let drag = $state<{ start: number; end: number } | null>(null);
  const shown = $derived(drag ?? { start, end });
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
    which = Math.abs(pos(m) - pos(start)) <= Math.abs(pos(m) - pos(end)) ? "start" : "end";
    track.setPointerCapture(e.pointerId);
    pressed = true;
    drag = { start, end };
    move(e);
  }
  function move(e: PointerEvent) {
    if (!pressed || !which || !drag) return;
    const m = minutesAt(e);
    // Keep at least 30 minutes of Curfew, start before end, and before where
    // a waiting change puts the other knob too, as the keys do: crossing it
    // would leave no Curfew to send with both.
    if (which === "start" && pos(m) < pos(drag.end) && (!pending || pos(m) < pos(pending.end))) drag = { ...drag, start: m };
    if (which === "end" && pos(m) > pos(drag.start) && (!pending || pos(m) > pos(pending.start))) drag = { ...drag, end: m };
    onpreview?.(drag);
  }
  function up() {
    if (!drag || !which) return;
    const d = drag, moved = which;
    drag = null; which = null; pressed = false;
    onpreview?.(null);
    if (d.start !== start || d.end !== end) onchange(d.start, d.end, moved);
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
    const d = drag ?? { start: pending?.start ?? start, end: pending?.end ?? end };
    // Keep at least 30 minutes of Curfew, start before end.
    const p = knob === "start" ? Math.min(pos(d.end) - STEP, Math.max(0, to(pos(d.start))))
      : Math.min(SPAN, Math.max(pos(d.start) + STEP, to(pos(d.end))));
    which = knob;
    drag = { ...d, [knob]: (FROM + p) % 1440 };
    onpreview?.(drag);
  }
  /** Sends what the keys chose. Back at the current Curfew, it clears what waits. */
  function keysDone() {
    if (pressed || !drag || !which) return;
    const d = drag, moved = which, from = pending ?? { start, end };
    drag = null; which = null;
    onpreview?.(null);
    if (d.start !== from.start || d.end !== from.end) onchange(d.start, d.end, moved);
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
  .knob:focus-visible { outline: 2px solid var(--voucher); outline-offset: 4px; }
  .ghost { position: absolute; top: 2px; width: 22px; height: 22px; margin-left: -11px; border-radius: 50%; border: 2px dashed var(--goal); }
</style>
