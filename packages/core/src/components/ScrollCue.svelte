<script lang="ts">
  // "↑ N" and "↓ N" over a scrolling list: how many of its rows are out of
  // view each way, kept short so the pill hides little of the rows under it. Tap one to go to that end. Put it in a
  // positioned box around the list; the list itself must be positioned too,
  // so its rows' offsets are measured from its top.
  //
  // A list too short to hold both pills apart (one at its top, one at its
  // foot) gets one pill at its foot with both halves instead, so they never
  // overlap.
  import { MOTION } from "../motion";
  /** `low`: the lower pill hangs over the box's bottom edge, clear of the rows. It hides nothing there,
   *  so it also counts a row the edge cuts off, and shows whenever there's more to scroll to.
   *  `rows`: a selector for the rows, for a list whose rows aren't its own children (a grid
   *  inside it); one element of each row is enough. `pinned`: how tall a heading pinned to the
   *  list's top is, so a row hidden under it counts as above. */
  let { target, low = false, rows: rowSelector, pinned = 0 }: { target: HTMLElement | undefined; low?: boolean; rows?: string; pinned?: number } = $props();

  /** The height both pills need apart: each 26 px, 4 px from its edge, and a gap between. */
  const APART = 26 * 2 + 4 * 2 + 6;
  let above = $state(0);
  let below = $state(0);
  let short = $state(false);
  function measure() {
    const countCut = low, pick = rowSelector, under = pinned; // Read on every pass, so the effect below always follows them.
    if (!target) return;
    const top = target.scrollTop, bottom = top + target.clientHeight;
    const rows = [...(pick ? target.querySelectorAll(pick) : target.children)] as HTMLElement[];
    above = top < 2 ? 0 : rows.filter((el) => el.offsetTop + el.offsetHeight <= top + under + 6).length;
    below = bottom >= target.scrollHeight - 2 ? 0 : rows.filter((el) => (countCut ? el.offsetTop + el.offsetHeight > bottom + 2 : el.offsetTop >= bottom - 6)).length;
    short = target.clientHeight < APART;
  }
  const paired = $derived(short && above > 0 && below > 0);
  const toTop = () => target?.scrollTo({ top: 0, behavior: "smooth" });
  const toEnd = () => target?.scrollTo({ top: target.scrollHeight, behavior: "smooth" });
  $effect(() => {
    const el = target;
    if (!el) return;
    measure();
    el.addEventListener("scroll", measure, { passive: true });
    // Rows come, go, grow, and move (a sort's slide ends after the change).
    const resized = new ResizeObserver(measure);
    resized.observe(el);
    // Rows inside a grid in the list (`rows`) can grow or shrink with the grid alone.
    if (rowSelector) for (const inner of el.children) resized.observe(inner);
    const changed = new MutationObserver(() => { measure(); setTimeout(measure, MOTION.move + 20); });
    changed.observe(el, { childList: true, subtree: !!rowSelector });
    return () => { el.removeEventListener("scroll", measure); resized.disconnect(); changed.disconnect(); };
  });
</script>

{#snippet up()}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M6 11l6-6 6 6" /></svg>{/snippet}
{#snippet down()}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M6 13l6 6 6-6" /></svg>{/snippet}

<button class="cue top" class:on={above > 0 && !paired} tabindex={above > 0 && !paired ? 0 : -1} aria-hidden={above === 0 || paired} aria-label="{above} more above" onclick={toTop}>
  {@render up()}{above}
</button>
<button class="cue bottom" class:low class:on={below > 0 && !paired} tabindex={below > 0 && !paired ? 0 : -1} aria-hidden={below === 0 || paired} aria-label="{below} more below" onclick={toEnd}>
  {@render down()}{below}
</button>
<div class="cue bottom pair" class:low class:on={paired} role="group" aria-label="Rows out of view" inert={!paired}>
  <button class="half" aria-label="{above} more above" onclick={toTop}>{@render up()}{above}</button>
  <i class="sep"></i>
  <button class="half" aria-label="{below} more below" onclick={toEnd}>{@render down()}{below}</button>
</div>

<style>
  .cue { position: absolute; left: 50%; z-index: 5; height: 26px; padding: 0 11px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); box-shadow: 0 4px 14px var(--shadow); color: var(--ink); font: 700 12px var(--font); display: flex; align-items: center; gap: 6px; cursor: pointer; white-space: nowrap; opacity: 0; pointer-events: none; transition: opacity var(--t-base), transform var(--t-base) var(--ease-out), var(--press); }
  .top { top: 4px; transform: translate(-50%, -6px); }
  .bottom { bottom: 4px; transform: translate(-50%, 6px); }
  .low { bottom: -17px; }
  .cue.on { opacity: 1; pointer-events: auto; transform: translate(-50%, 0); }
  .cue:focus-visible, .half:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; }
  /* Both halves in one pill; each half is its own button. */
  .pair { padding: 0 4px; gap: 0; cursor: default; }
  .half { height: 100%; padding: 0 8px; border: 0; border-radius: 999px; background: none; color: inherit; font: inherit; display: flex; align-items: center; gap: 6px; cursor: pointer; }
  .sep { width: 1px; height: 12px; background: var(--line); }
</style>
