<script lang="ts">
  // The phone's tab bar: Today, Trends, and Rules. While Trends is open its
  // tab becomes a pill holding the page selector (1, 2, 3 ...), with the
  // tablet page bar's sliding highlight: its leading edge goes first and the
  // trailing edge follows, and a tap jumps straight to the page. Swiping the
  // pages moves it too (phonepages.svelte.ts).
  //
  // Today and Rules never move: the pill reaches into the empty room beside
  // their labels and no further. Numbers that don't fit scroll sideways, the
  // pill fades at an edge with more beyond it, and the page in view is kept
  // in view.
  import { phonePages } from "$core/phonepages.svelte";
  // "log" is still accepted from the layout, though the Log is now a card among Trends' pages.
  let { active }: { active: "today" | "trends" | "log" | "rules" } = $props();
  const tabs = [
    { id: "today", href: "/", label: "Today", path: "M3 8a2 2 0 0 0 0 4v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4a2 2 0 0 0 0-4V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2z" },
    { id: "trends", href: "/trends", label: "Trends", path: "M5 20V11M12 20V4M19 20v-6" },
    { id: "rules", href: "/rules", label: "Rules", path: "M4 7h10M18 7h2M4 17h4M12 17h8M16 5a2 2 0 1 1 0 4 2 2 0 0 1 0-4zM10 15a2 2 0 1 1 0 4 2 2 0 0 1 0-4z" },
  ] as const;
  const paging = $derived(active === "trends" && !phonePages.arranging);
  const n = $derived(phonePages.count);

  let scroller = $state<HTMLDivElement>();
  /** More numbers out of view before the first one shown, and after the last. */
  let before = $state(false);
  let after = $state(false);
  function measure() {
    if (!scroller) return;
    before = scroller.scrollLeft > 1;
    after = scroller.scrollLeft + scroller.clientWidth < scroller.scrollWidth - 1;
  }
  $effect(() => {
    const el = scroller;
    if (!el) return;
    measure();
    el.addEventListener("scroll", measure, { passive: true });
    const resized = new ResizeObserver(measure);
    resized.observe(el);
    // The numbers too: the pill stays put while their count changes.
    if (el.firstElementChild) resized.observe(el.firstElementChild);
    return () => { el.removeEventListener("scroll", measure); resized.disconnect(); };
  });
  // Keep the page in view in view, with a number's room to spare each side so
  // there's always a hint of what's next.
  // Measured a frame later, once the numbers have their final widths.
  let placed = false;
  $effect(() => {
    const el = scroller, a = phonePages.a, b = phonePages.b;
    if (!el) return;
    const frame = requestAnimationFrame(() => {
      const buttons = el.querySelectorAll<HTMLElement>("button");
      if (!buttons.length || el.scrollWidth <= el.clientWidth) return;
      const first = buttons[Math.max(0, a - 1)], last = buttons[Math.min(buttons.length - 1, b + 1)];
      const from = first.offsetLeft, to = last.offsetLeft + last.offsetWidth;
      const left = from < el.scrollLeft ? from : to > el.scrollLeft + el.clientWidth ? to - el.clientWidth : null;
      if (left !== null) el.scrollTo({ left, behavior: placed ? "smooth" : "instant" });
      placed = true;
    });
    return () => cancelAnimationFrame(frame);
  });
</script>

<nav class:paging>
  {#each tabs as t (t.id)}
    <!-- One box per tab, so Trends' can grow (and the others give way) smoothly. -->
    <div class="tab" class:pager={t.id === "trends"}>
      <a href={t.href} class:on={t.id === active} aria-current={t.id === active ? "page" : undefined}
        aria-hidden={t.id === "trends" && paging ? "true" : undefined} tabindex={t.id === "trends" && paging ? -1 : undefined}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d={t.path} /></svg>
        {t.label}
      </a>
      {#if t.id === "trends"}
        <!-- Always here, so it can grow out of the Trends icon as Trends opens and shrink back into it as Trends closes. -->
        <div class="pages" role="tablist" aria-label="Pages of charts" inert={!paging}>
          <div class="scroller" class:before class:after bind:this={scroller} style="--n: {n}">
          <div class="track">
            <!-- One highlight behind the numbers, stretching over both pages while a swipe sits across two. -->
            <span class="thumb" class:right={phonePages.right} style="left: {(phonePages.a / n) * 100}%; right: {((n - 1 - phonePages.b) / n) * 100}%"></span>
            {#each Array(n) as _, i (i)}
              {@const on = i >= phonePages.a && i <= phonePages.b}
              <button role="tab" aria-selected={on} aria-label="Page {i + 1}" class:on onclick={() => phonePages.go?.(i)}>{i + 1}</button>
            {/each}
          </div>
          </div>
        </div>
      {/if}
    </div>
  {/each}
</nav>

<style>
  nav { display: flex; align-items: center; gap: 4px; border-top: 1px solid var(--divider); padding: 4px 8px calc(10px + env(safe-area-inset-bottom)); }
  .tab { flex: 1 1 0; min-width: 0; min-height: 48px; display: flex; align-items: center; }
  /* The pill spills into Today's and Rules' tabs, up to 30 px from the middle
     of each (their labels are about 36 px wide), so neither label moves. */
  .tab.pager { position: relative; }
  .tab.pager .pages { position: absolute; left: calc(-50% + 30px); right: calc(-50% + 30px); top: 50%; translate: 0 -50%; }
  /* Trends opening: its icon and label shrink into a dot-sized pill where the
     icon was, and the pill widens out of it to the selector's full width.
     Trends closing plays it back, the pill drawing in to the icon's spot. */
  .pages { clip-path: inset(0 calc(50% - 22px) round 999px); opacity: 0; pointer-events: none;
    transition: clip-path var(--t-move) var(--ease-out), opacity var(--t-quick) var(--ease-out); }
  .paging .pages { clip-path: inset(0 0 round 999px); opacity: 1; pointer-events: auto; }
  .tab.pager a { transition: opacity var(--t-quick) var(--ease-out), scale var(--t-move) var(--ease-out), color var(--t-quick), var(--press); }
  .paging .tab.pager a { opacity: 0; scale: .6; pointer-events: none; }
  a { flex: 1; align-self: stretch; text-decoration: none; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; background: none; border: 0; color: var(--muted); font: 500 12px var(--font); transition: color var(--t-quick), var(--press); }
  /* The highlight fades from tab to tab, as ZoomSwitch's does. */
  a.on { color: var(--voucher); }
  .pages { padding: 3px; border-radius: 999px; background: var(--raised); border: 1px solid var(--line); }
  /* The numbers share the pill evenly while they fit, and are 40 px each
     when they don't, so they scroll. The numbers fade at an edge with more
     past it; the pill's own edge stays sharp. */
  .scroller { container-type: inline-size; overflow-x: auto; scrollbar-width: none; overscroll-behavior-x: contain; border-radius: 999px; --fade: 28px; }
  .scroller::-webkit-scrollbar { display: none; }
  .scroller.before { mask-image: linear-gradient(to right, transparent, #000 var(--fade)); }
  .scroller.after { mask-image: linear-gradient(to left, transparent, #000 var(--fade)); }
  .scroller.before.after { mask-image: linear-gradient(to right, transparent, #000 var(--fade), #000 calc(100% - var(--fade)), transparent); }
  /* The numbers share the track evenly, so the highlight's edges sit at whole fractions of it. */
  .track { position: relative; display: flex; width: max-content; min-width: 100%; }
  .thumb { position: absolute; top: 0; bottom: 0; border-radius: 999px; background: var(--line); transition: left var(--t-move) var(--ease-out), right var(--t-move) var(--ease-out) var(--t-trail); }
  /* The edge on the side it's heading leads; the far edge follows a beat later, in one stretch and shrink. */
  .thumb.right { transition: right var(--t-move) var(--ease-out), left var(--t-move) var(--ease-out) var(--t-trail); }
  .pages button { position: relative; flex: 1 0 auto; width: max(40px, 100cqw / var(--n)); height: 34px; padding: 0; border: 0; border-radius: 999px; background: none; color: var(--muted); font: 700 13px var(--mono); cursor: pointer; transition: color var(--t-base), var(--press); }
  .pages button.on { color: var(--ink); }
</style>
