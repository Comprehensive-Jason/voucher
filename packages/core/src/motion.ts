// Every animation's timing and easing, in one place. CSS reads them as
// variables on the root (set in +layout.svelte: --t-quick, --t-base,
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

/** The CSS variables for the root element. */
export function motionVars(): string {
  const r = reduced();
  return Object.entries(MOTION).map(([k, v]) => `--t-${k}: ${r ? 1 : v}ms`).join("; ")
    + `; --ease-out: ${EASE.out}; --ease-in: ${EASE.in}; --ease-out-cubic: ${EASE.outCubic}`;
}

/** A notice or card appearing or being dismissed. In a column ("y") it opens
 *  out and fades in, or folds away and fades out, so the cards below follow
 *  smoothly. In a row ("x"), where its width is shared out, it fades and
 *  grows in place instead. */
export function reveal(node: Element, { axis = "y" as "x" | "y", duration = ms("base") } = {}) {
  if (axis === "x") return { duration, easing: easeOut, css: (t: number) => `opacity: ${t}; transform: scale(${0.96 + 0.04 * t})` };
  const s = slide(node, { axis, duration, easing: easeOut });
  // The gap a flex column leaves beside it closes with it: left alone, the
  // gap would go all at once with the node, a jump at the end. It closes on
  // the side it's on, above unless the node comes first, so the node never
  // reaches past the column's end and makes it scroll.
  const parent = node.parentElement, column = parent && getComputedStyle(parent);
  const gap = column && column.display.endsWith("flex") && column.flexDirection === "column" && parent.childElementCount > 1 ? parseFloat(column.rowGap) || 0 : 0;
  const side = node.previousElementSibling ? "margin-top" : "margin-bottom";
  const margin = parseFloat(getComputedStyle(node).getPropertyValue(side)) || 0;
  return { ...s, css: (t: number, u: number) => `${s.css?.(t, u) ?? ""}; opacity: ${t}; ${side}: ${margin * t - gap * u}px` };
}
