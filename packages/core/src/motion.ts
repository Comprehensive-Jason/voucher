// Every animation's timing and easing, in one place. CSS reads them as
// variables on the root (applyMotion: --t-quick, --t-base,
// --t-move, --t-slow, --t-emphasis, --t-stagger, --t-cascade, --t-trail,
// --ease-out, --ease-in); Svelte
// transitions, flips, and timers import them from here. Change a value here
// and every animation of that kind changes with it.
import { cubicIn, cubicOut } from "svelte/easing";
import { slide } from "svelte/transition";

/** Durations in ms, by what kind of change they're for. */
export const MOTION = {
  /** Small state flips: a switch, a button press. */
  quick: 150,
  /** Things appearing, leaving, or changing colour: notices, pills, crossfades, a scrim. */
  base: 250,
  /** Things moving to a new place: rows sorting, sheets and pages sliding, bars and cells filling. */
  move: 380,
  /** Slower arrivals and departures: a Voucher dropping in, a full bar fading as it's spent. */
  slow: 600,
  /** One-off flourishes: the ping ring, the flash on a filled bar. */
  emphasis: 900,
  /** The gap between neighbours moving one after another, such as Bank cells. */
  stagger: 60,
  /** The same, for many small neighbours, such as a chart's bars rising in turn. */
  cascade: 12,
  /** How far a sliding highlight's trailing edge lags its leading one, so it stretches as it moves. */
  trail: 90,
} as const;

/** How long a short message at the spot ($core/toast.svelte.ts) stays before
 *  it fades: long enough to read twice. Not shortened for reduced motion,
 *  since it's reading time, not movement. */
export const HOLD_MS = 4000;

/** Easing curves: out for things arriving or settling, in for things leaving. */
export const EASE = {
  out: "cubic-bezier(.2, .8, .2, 1)",
  in: "cubic-bezier(.4, 0, .8, .4)",
  /** easeOut (Svelte's cubicOut) exactly, for a CSS transition that must keep step with a Svelte transition beside it. */
  outCubic: "cubic-bezier(.3333, 1, .6667, 1)",
} as const;
export const easeOut = cubicOut;
export const easeIn = cubicIn;

/** Whether the person asked their device for less motion. */
export const reduced = () => typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A duration from MOTION, or 0 when the device asks for less motion. */
export const ms = (kind: keyof typeof MOTION) => (reduced() ? 0 : MOTION[kind]);

/** A chart's new zoom level or date range fading in from a little larger
 *  (zooming out, to a longer span) or smaller (zooming in), as the bar graph
 *  does between Day, Week, and Month. */
export function zoomFade(_node: Element, { out }: { out: boolean }) {
  return { duration: ms("move"), easing: easeOut, css: (t: number) => `opacity: ${t}; transform: scale(${1 + (out ? 0.06 : -0.06) * (1 - t)})` };
}

/** A bar's segment growing in from nothing, or folding away to nothing, at
 *  the pace its neighbours change height (theirs eases on --ease-out-cubic).
 *  It reads its height from its own --h, so it lands where that is when it
 *  ends, even if it changed meanwhile. `on: false` makes it instant. */
export function growBar(_node: Element, { on = true } = {}) {
  return { duration: on ? ms("move") : 0, easing: easeOut, css: (t: number) => `height: calc(var(--h) * ${t})` };
}

/** Sets them as CSS variables on the root; each app's layout calls it before anything draws. */
export function applyMotion() {
  if (typeof document === "undefined") return;
  const root = document.documentElement.style, r = reduced();
  for (const [k, v] of Object.entries(MOTION)) root.setProperty(`--t-${k}`, `${r ? 1 : v}ms`);
  root.setProperty("--ease-out", EASE.out);
  root.setProperty("--ease-in", EASE.in);
  root.setProperty("--ease-out-cubic", EASE.outCubic);
}

/** Elements driven by `reveal()`, so `revealFrame` waits for their intro instead of snapping open early. */
const revealing = new WeakSet<Element>();

/** A notice or card appearing or being dismissed. In a column ("y") it opens
 *  out and fades in, or folds away and fades out, so the cards below follow
 *  smoothly. In a row ("x"), where its width is shared out, it fades and
 *  grows in place instead. */
export function reveal(node: Element, { axis = "y" as "x" | "y" } = {}) {
  const duration = ms("base");
  revealing.add(node);
  if (axis === "x") return { duration, easing: easeOut, css: (t: number) => `opacity: ${t}; transform: scale(${0.96 + 0.04 * t})` };
  const s = slide(node, { axis, duration, easing: easeOut });
  // The gap a flex column leaves beside it closes with it: left alone, the
  // gap would go all at once with the node, a jump at the end. It closes on
  // the side it's on, above unless the node comes first, so the node never
  // reaches past the column's end and makes it scroll.
  const parent = node.parentElement, column = parent && getComputedStyle(parent);
  const gap = column && column.display.endsWith("flex") && column.flexDirection === "column" && parent.childElementCount > 1 ? parseFloat(column.rowGap) || 0 : 0;
  const side = node.previousElementSibling ? "margin-top" : "margin-bottom";
  const style = getComputedStyle(node);
  const margin = parseFloat(style.getPropertyValue(side)) || 0;
  // Browsers round any positive border width up to 1px, so a bordered card
  // would stall at 2px until removal. Once height*t can no longer hold the
  // padding and borders, drop those borders so height keeps shrinking to 0.
  const h = parseFloat(style.height) || 0;
  const pad = (parseFloat(style.paddingTop) || 0) + (parseFloat(style.paddingBottom) || 0);
  const bt = parseFloat(style.borderTopWidth) || 0, bb = parseFloat(style.borderBottomWidth) || 0;
  const border = (bt ? Math.max(bt, 1) : 0) + (bb ? Math.max(bb, 1) : 0);
  const dropBorder = style.boxSizing === "border-box" && border > 0;
  return {
    ...s,
    css: (t: number, u: number) => {
      // Drop one keyframe band early (border * 2) so WAAPI interpolation between
      // keyframes never produces a tiny positive border that rounds back to 1px.
      const noBorder = dropBorder && h * t <= pad * t + border * 2 ? "; border-top-width: 0; border-bottom-width: 0" : "";
      // Clip, not hidden: Svelte copies "hidden" onto the node's own style, and
      // leaves it there when a node that was leaving comes back (out: alone).
      return `${s.css?.(t, u) ?? ""}; overflow: clip; opacity: ${t}; ${side}: ${margin * t - gap * u}px${noBorder}`;
    },
  };
}

/** Keeps a wrapper around `reveal()` children (such as RulesNotices' frame)
 *  from jumping when the first child enters or the last one leaves. In a flex
 *  column (`row = false`), it folds its parent's gap in step with the child
 *  instead of hiding with display:none at the end. In a header row (`row = true`),
 *  it eases the extra height above the header's own floor. */
export function revealFrame(frame: HTMLElement, row = false) {
  const list = frame.firstElementChild as HTMLElement | null;
  if (!list) return {};
  let isRow = row;
  const leaving = new Set<Element>();
  let anim: Animation | undefined;

  const isFlow = (el: Element) => {
    const pos = getComputedStyle(el).position;
    return pos !== "fixed" && pos !== "absolute";
  };
  const liveCount = () => [...list.children].filter((el) => !leaving.has(el) && isFlow(el)).length;

  const columnGap = () => {
    const parent = frame.parentElement, cs = parent && getComputedStyle(parent);
    if (!cs || !cs.display.endsWith("flex") || cs.flexDirection !== "column" || parent.childElementCount <= 1) return null;
    const gap = parseFloat(cs.rowGap) || 0;
    if (!gap) return null;
    return { side: (frame.previousElementSibling ? "marginTop" : "marginBottom") as "marginTop" | "marginBottom", gap };
  };

  /** Content height the enclosing header keeps even with no notices (back button, title, or min-height). */
  const rowFloor = () => {
    const header = frame.closest("header");
    if (!header) return null;
    const cs = getComputedStyle(header);
    const min = Math.max(0, (parseFloat(cs.minHeight) || 0) - (parseFloat(cs.paddingTop) || 0) - (parseFloat(cs.paddingBottom) || 0));
    const siblings = [...header.children].filter((c) => !c.contains(frame)).map((c) => c.getBoundingClientRect().height);
    return Math.max(min, ...siblings);
  };

  const clearMargins = () => {
    frame.style.marginTop = "";
    frame.style.marginBottom = "";
  };

  let open = liveCount() > 0;
  // Set initial collapsed gap synchronously before first paint.
  if (!isRow && !open) {
    const g = columnGap();
    if (g) frame.style[g.side] = `${-g.gap}px`;
  }

  function apply(nextOpen: boolean, animate: boolean) {
    if (nextOpen === open) return;
    open = nextOpen;
    const baseDuration = animate ? ms("base") : 0;

    if (isRow) {
      const floor = rowFloor();
      if (floor === null) return;
      const fromVal = parseFloat(getComputedStyle(frame).marginTop) || 0;
      anim?.cancel();
      anim = undefined;
      const extra = Math.max(0, frame.getBoundingClientRect().height - floor);
      const span = extra / 2;
      const toVal = open ? 0 : -span;
      clearMargins();
      if (!open && toVal !== 0) frame.style.marginTop = frame.style.marginBottom = `${toVal}px`;
      const dur = baseDuration && span > 0 ? baseDuration * Math.min(1, Math.abs(toVal - fromVal) / span) : baseDuration;
      if (dur > 0 && Math.abs(toVal - fromVal) > 0.01) {
        anim = frame.animate(
          [{ marginTop: `${fromVal}px`, marginBottom: `${fromVal}px` }, { marginTop: `${toVal}px`, marginBottom: `${toVal}px` }],
          { duration: dur, easing: EASE.outCubic },
        );
      }
      return;
    }

    const g = columnGap();
    if (!g) {
      anim?.cancel();
      anim = undefined;
      clearMargins();
      return;
    }
    // Sum both vertical margins so a collapse applied to marginBottom on cold start
    // (before siblings mount above the frame) transfers smoothly onto marginTop.
    const cs = getComputedStyle(frame);
    const fromVal = (parseFloat(cs.marginTop) || 0) + (parseFloat(cs.marginBottom) || 0);
    anim?.cancel();
    anim = undefined;
    clearMargins();
    const toVal = open ? 0 : -g.gap;
    if (!open) frame.style[g.side] = `${toVal}px`;
    const dur = baseDuration ? baseDuration * Math.min(1, Math.abs(toVal - fromVal) / g.gap) : 0;
    if (dur > 0 && Math.abs(toVal - fromVal) > 0.01) {
      anim = frame.animate([{ [g.side]: `${fromVal}px` }, { [g.side]: `${toVal}px` }], { duration: dur, easing: EASE.outCubic });
    }
  }

  const onIntro = (e: Event) => {
    const el = e.target as Element;
    if (el.parentElement !== list) return;
    leaving.delete(el);
    apply(liveCount() > 0, true);
  };
  const onOutro = (e: Event) => {
    const el = e.target as Element;
    if (el.parentElement !== list) return;
    leaving.add(el);
    apply(liveCount() > 0, true);
  };

  // Capture phase catches Svelte's non-bubbling introstart/outrostart events on direct children.
  list.addEventListener("introstart", onIntro, { capture: true });
  list.addEventListener("outrostart", onOutro, { capture: true });

  const mo = new MutationObserver((records) => {
    const added: Element[] = [];
    for (const r of records) {
      for (const n of r.removedNodes) if (n instanceof Element) leaving.delete(n);
      for (const n of r.addedNodes) if (n instanceof Element) added.push(n);
    }
    // In a header row, prime the negative margin before first paint so the
    // dummy frame before introstart never flashes the header taller.
    if (isRow && !open && leaving.size === 0 && added.some((el) => revealing.has(el))) {
      const floor = rowFloor();
      if (floor !== null) {
        const extra = Math.max(0, frame.getBoundingClientRect().height - floor);
        if (extra > 0) frame.style.marginTop = frame.style.marginBottom = `${-extra / 2}px`;
      }
      return;
    }
    if (isRow && list.children.length === 0) {
      anim?.cancel();
      anim = undefined;
      clearMargins();
      open = false;
      return;
    }
    // Any child added via reveal() waits for its introstart; non-transitioning children sync at once.
    if (added.some((el) => revealing.has(el))) return;
    apply(liveCount() > 0, false);
  });
  mo.observe(list, { childList: true });

  return {
    update(nextRow: boolean) {
      if (nextRow === isRow) return;
      isRow = nextRow;
      anim?.cancel();
      anim = undefined;
      clearMargins();
      open = liveCount() > 0;
      if (!isRow && !open) {
        const g = columnGap();
        if (g) frame.style[g.side] = `${-g.gap}px`;
      }
    },
    destroy() {
      anim?.cancel();
      list.removeEventListener("introstart", onIntro, { capture: true });
      list.removeEventListener("outrostart", onOutro, { capture: true });
      mo.disconnect();
    },
  };
}
