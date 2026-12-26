<script lang="ts">
  // A rule's slider. The green fill shows how strict the rule is: it runs from
  // the knob to the loose end, so the stricter the setting, the more green.
  // The hatched part is the room left on the strict side. Moving toward the
  // strict end applies now; moving toward the loose end waits for 06:00 and
  // leaves a dashed ghost knob where the pending value will land.
  // `kind="unlock"` is the same with a salmon fill, since salmon means Unlock.
  // `kind="goal"` draws a plain amber fill instead, with no strict or loose side.
  // `strict="right"` flips the sides, for rates where a bigger number is
  // stricter (more minutes per Voucher). `small` is the compact source slider.
  // A swipe up or down that starts on the track scrolls the page and changes
  // nothing. The arrow keys, Home, and End move the knob, from the waiting
  // value if there is one, and the change is sent when the key is let go.
  // With `onchoose` nothing is sent from here: the knob stays where it was
  // let go (`chosen`) until the page confirms the value or drops it.
  let { min, max, step = 1, value, pending = null, kind = "limit", strict = "left", small = false, label, chosen = null, onpreview, onchoose, onchange }: {
    min: number; max: number; step?: number; value: number; pending?: number | null;
    kind?: "limit" | "unlock" | "goal"; strict?: "left" | "right"; small?: boolean;
    /** What the slider sets, for screen readers ("Unlock length"). */
    label: string;
    /** Told the value the knob is snapped to while dragging, for the label to show; null when let go. */
    onpreview?: (value: number | null) => void;
    /** The value let go on, waiting to be confirmed. */
    chosen?: number | null;
    /** Told the value let go on, or null when it's back where it was. */
    onchoose?: (value: number | null) => void;
    /** Sends a value, resolving once the answer is in `value` and
     *  `pending`; false (or a promise of it) when the Ledger didn't take it. */
    onchange?: (value: number) => unknown;
  } = $props();

  let track: HTMLDivElement;
  let dragging = $state<number | null>(null);
  const shown = $derived(dragging ?? chosen ?? value);
  // Clamped: a value saved outside today's range still draws on the track.
  const pct = (v: number) => Math.min(100, Math.max(0, ((v - min) / (max - min)) * 100));

  function at(e: PointerEvent): number {
    const r = track.getBoundingClientRect();
    const raw = min + ((e.clientX - r.left) / r.width) * (max - min);
    return Math.min(max, Math.max(min, Math.round(raw / step) * step));
  }
  /** The value last sent: quick presses go on from it rather than from an
   *  answer that hasn't caught up, and sends go out in order. It's dropped
   *  when the Ledger turns it down, or, once its send is done, when `value`
   *  and `pending` show it (at once, or with a later answer if the read
   *  after the send failed). */
  let sent = $state<number | null>(null);
  /** Once the last send is done: what `value` and `pending` showed then.
   *  The first answer after that (it shows the send, or something since
   *  changed it elsewhere) lets `sent` go. */
  let settled = $state<{ on: number } | null>(null);
  let sends = 0;
  let sending: Promise<unknown> = Promise.resolve();
  function send(v: number) {
    sent = v;
    settled = null;
    const mine = ++sends;
    sending = sending.then(() => onchange?.(v)).then((took) => took !== false, () => false).then((took) => {
      if (sends !== mine) return;
      if (took) settled = { on: pending ?? value };
      else sent = null;
    });
  }
  $effect(() => {
    const shown = pending ?? value;
    if (settled && sent !== null && (shown === sent || shown !== settled.on)) { sent = null; settled = null; }
  });
  /** Whether a pointer is pressed on the track, as opposed to keys moving the knob. */
  let pressed = false;
  function down(e: PointerEvent) { track.setPointerCapture(e.pointerId); pressed = true; dragging = at(e); onpreview?.(dragging); }
  function move(e: PointerEvent) {
    if (!pressed || dragging === null) return;
    const v = at(e);
    if (v !== dragging) { dragging = v; onpreview?.(v); }
  }
  function up() {
    if (dragging === null) return;
    const v = dragging;
    dragging = null; pressed = false;
    onpreview?.(null);
    if (onchoose) onchoose(v === value || v === pending ? null : v);
    else if (v !== value) send(v);
  }
  /** The browser took the touch for scrolling: put the knob back, change nothing. */
  function cancel() {
    if (dragging === null) return;
    dragging = null; pressed = false;
    onpreview?.(null);
  }
  const KEYS: Record<string, (v: number) => number> = {
    ArrowLeft: (v) => v - step, ArrowDown: (v) => v - step, ArrowRight: (v) => v + step, ArrowUp: (v) => v + step,
    Home: () => min, End: () => max,
  };
  function key(e: KeyboardEvent) {
    const to = KEYS[e.key];
    // Alt+Left and the like belong to the window, not the slider.
    if (!to || e.altKey || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    const v = Math.min(max, Math.max(min, to(dragging ?? chosen ?? sent ?? pending ?? value)));
    if (v !== dragging) { dragging = v; onpreview?.(v); }
  }
  /** Sends what the keys chose. Back at the current value, it clears what waits. */
  function keysDone() {
    if (pressed || dragging === null) return;
    const v = dragging;
    dragging = null;
    onpreview?.(null);
    if (onchoose) onchoose(v === (pending ?? value) ? null : v);
    else if (v !== (sent ?? pending ?? value)) send(v);
  }
</script>

<div
  class="track"
  class:small
  class:unlock={kind === "unlock"}
  bind:this={track}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={cancel}
  onkeydown={key}
  onkeyup={(e) => e.key in KEYS && keysDone()}
  onblur={keysDone}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={shown}
>
  {#if kind === "goal"}
    <div class="rail" style="left: 0; right: 0; background: var(--line)"></div>
    <div class="rail" style="left: 0; width: {pct(shown)}%; background: var(--goal)"></div>
  {:else if strict === "left"}
    <div class="rail room" style="left: 0; width: {pct(value)}%"></div>
    <div class="rail strictness" style="left: {pct(value)}%; right: 0"></div>
  {:else}
    <div class="rail strictness" style="left: 0; width: {pct(value)}%"></div>
    <div class="rail room" style="left: {pct(value)}%; right: 0"></div>
  {/if}
  {#if pending !== null}<div class="ghost" style="left: {pct(pending)}%"></div>{/if}
  <div class="knob" class:goal={kind === "goal"} style="left: {pct(shown)}%"></div>
</div>

<style>
  /* Sideways drags are the slider's; up and down stay the page's scroll. */
  .track { position: relative; height: 28px; touch-action: pan-y; cursor: pointer; border-radius: 14px; }
  .track:focus-visible { outline-offset: 4px; }
  .rail { position: absolute; top: 11px; height: 6px; border-radius: 3px; }
  .strictness { background: var(--voucher); }
  .room { background: repeating-linear-gradient(135deg, var(--line-strong) 0 4px, var(--well) 4px 8px); }
  .knob { position: absolute; top: 2px; width: 24px; height: 24px; margin-left: -12px; border-radius: 50%; background: var(--ink); box-shadow: 0 0 0 4px var(--voucher-glow); }
  .knob.goal { box-shadow: 0 0 0 4px var(--goal-glow); }
  .unlock .strictness { background: var(--spend); }
  .unlock .knob { box-shadow: 0 0 0 4px var(--spend-glow); }
  .small .knob { top: 4px; width: 20px; height: 20px; margin-left: -10px; box-shadow: none; }
  .small .ghost { top: 4px; width: 18px; height: 18px; margin-left: -9px; }
  .ghost { position: absolute; top: 2px; width: 22px; height: 22px; margin-left: -11px; border-radius: 50%; border: 2px dashed var(--goal); }
</style>
