<script lang="ts">
  // "↑ N" and "↓ N" over a scrolling list: how many of its rows are out of
  // view each way. Tap one to go to that end. Put it in a positioned box
  // around the list; the list itself must be positioned too, so its rows'
  // offsets are measured from its top.
  //
  // Each pill hangs over its edge of the box, half outside it: the upper one
  // over the heading line above the list, the lower one over the space under
  // it, so neither hides the rows. Since they hide nothing, a row the edge
  // only cuts off counts too, and a pill shows whenever there's more to
  // scroll to.
  //
  // A list too short to hold both pills apart gets one pill at its foot with
  // both halves instead, so they never overlap.
  import { MOTION } from "../motion";
  /** `foot`: something sits right under the box (a line of text), so the lower pill stays
   *  inside it, over the last rows, and counts only rows wholly out of view.
   *  `rows`: a selector for the rows, for a list whose rows aren't its own children (a grid
   *  inside it); one element of each row is enough. `pinned`: how tall a heading pinned to the
   *  list's top is, so a row hidden under it counts as above. `x`: where across the box the pills
   *  center, for a heading above that's left-aligned and would sit under a centered pill.
   *  `low`: the line above the box has no room for a pill, so the count above goes in the lower
   *  pill too (both halves in one when there are rows each way). */
  let { target, foot = false, rows: rowSelector, pinned = 0, x = "50%", low = false }: { target: HTMLElement | undefined; foot?: boolean; rows?: string; pinned?: number; x?: string; low?: boolean } = $props();

  /** The height both pills need apart: the part of each inside the box (11 px over an edge, or
   *  all 26 px 4 px from it when the lower one sits inside), and a gap between. */
  const apart = $derived(11 + (foot ? 26 + 4 : 11) + 6);
  let above = $state(0);
  let below = $state(0);
  let short = $state(false);
  function measure() {
    const inside = foot, pick = rowSelector, under = pinned, need = apart; // Read on every pass, so the effect below always follows them.
    if (!target) return;
    const top = target.scrollTop, bottom = top + target.clientHeight;
    const rows = [...(pick ? target.querySelectorAll(pick) : target.children)] as HTMLElement[];
    // A row that reaches over the gap under it (a negative bottom margin) ends where its margin does.
    const reach = pick && rows[0] ? Math.min(0, parseFloat(getComputedStyle(rows[0]).marginBottom) || 0) : 0;
    above = top < 2 ? 0 : rows.filter((el) => el.offsetTop < top + under - 2).length;
    below = bottom >= target.scrollHeight - 2 ? 0 : rows.filter((el) => (inside ? el.offsetTop >= bottom - 6 : el.offsetTop + el.offsetHeight + reach > bottom + 2)).length;
    short = target.clientHeight < need;
  }
  const paired = $derived((short || low) && above > 0 && below > 0);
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
    let settled: ReturnType<typeof setTimeout> | undefined;
    const changed = new MutationObserver(() => { measure(); clearTimeout(settled); settled = setTimeout(measure, MOTION.move + 20); });
    changed.observe(el, { childList: true, subtree: !!rowSelector });
    return () => { el.removeEventListener("scroll", measure); resized.disconnect(); changed.disconnect(); clearTimeout(settled); };
  });
</script>

{#snippet up()}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M6 11l6-6 6 6" /></svg>{/snippet}
{#snippet down()}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M6 13l6 6 6-6" /></svg>{/snippet}

<button class="cue" class:top={!low} class:bottom={low} style:left={x} class:foot={low && foot} class:on={above > 0 && !paired} tabindex={above > 0 && !paired ? 0 : -1} aria-hidden={above === 0 || paired} aria-label="{above} more above" onclick={toTop}>
  {@render up()}{above}
</button>
<button class="cue bottom" style:left={x} class:foot class:on={below > 0 && !paired} tabindex={below > 0 && !paired ? 0 : -1} aria-hidden={below === 0 || paired} aria-label="{below} more below" onclick={toEnd}>
  {@render down()}{below}
</button>
<div class="cue bottom pair" style:left={x} class:foot class:on={paired} role="group" aria-label="Rows out of view" inert={!paired}>
  <button class="half" aria-label="{above} more above" onclick={toTop}>{@render up()}{above}</button>
  <i class="sep"></i>
  <button class="half" aria-label="{below} more below" onclick={toEnd}>{@render down()}{below}</button>
</div>

<style>
  .cue { position: absolute; left: 50%; z-index: 5; height: 26px; padding: 0 11px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); box-shadow: 0 4px 14px var(--shadow); color: var(--ink); font: 700 12px var(--font); display: flex; align-items: center; gap: 6px; cursor: pointer; white-space: nowrap; opacity: 0; pointer-events: none; transition: opacity var(--t-base), transform var(--t-base) var(--ease-out), var(--press); }
  /* 11 px of each pill inside the box, the rest over its edge: inside a card's 16 px padding. */
  .top { top: -15px; transform: translate(-50%, -6px); }
  .bottom { bottom: -15px; transform: translate(-50%, 6px); }
  .foot { bottom: 4px; }
  .cue.on { opacity: 1; pointer-events: auto; transform: translate(-50%, 0); }
  /* Both halves in one pill; each half is its own button. */
  .pair { padding: 0 4px; gap: 0; cursor: default; }
  .half { height: 100%; padding: 0 8px; border: 0; border-radius: 999px; background: none; color: inherit; font: inherit; display: flex; align-items: center; gap: 6px; cursor: pointer; }
  .sep { width: 1px; height: 12px; background: var(--line); }
</style>
