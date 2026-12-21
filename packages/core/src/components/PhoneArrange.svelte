<script lang="ts">
  // Arranging on a phone. The phone's Trends shows the cards a page at a
  // time, in the arrangement kept on the phone ($core/arrangement.svelte.ts);
  // dragging cards across sideways pages on a small screen is fiddly, so
  // arranging there is a list instead: every card in order, grouped by the
  // page it lands on, each with its height and Hide. Drag a card by its grip
  // (or hold it anywhere else) to move it; the pages regroup as it passes.
  // Tap its name to read what it's for; a card with tabs shows them over its
  // explanation, which follows the open one. Hidden cards wait at the end, with
  // the way back to the default. The tablet arranges in place instead
  // (Dashboard.svelte); both change the same kind of arrangement.
  import { tick } from "svelte";
  import { flip } from "svelte/animate";
  import { useArrangement } from "../arrangement.svelte";
  import { EASE, easeOut, ms, reveal } from "../motion";
  import { explain, type About } from "../about";
  import AboutText from "./AboutText.svelte";
  import PanelOptions from "./PanelOptions.svelte";
  import ZoomSwitch from "./ZoomSwitch.svelte";

  let { about, focus = null, ondone }: {
    /** What each card is for and how to read it. */
    about: Record<string, About>;
    /** The card that was held to start arranging: scrolled into view and lit for a moment. */
    focus?: string | null;
    ondone: () => void;
  } = $props();

  const arrangement = useArrangement();
  const PANELS = arrangement.panels;
  const HOLD_MS = 450;

  /** While a drag is under way, the order it would leave; applied on release. */
  let preview = $state<string[] | null>(null);
  const order = $derived(preview ?? arrangement.order);
  /** The list: each page's label, then its cards, flat, so a card moving to another page stays the same element under the finger. */
  const items = $derived(arrangement.flow(order).flatMap((page, i) => [{ key: `page${i}`, page: i, id: null as string | null }, ...page.map((id) => ({ key: id, page: i, id }))]));
  /** Cards whose explanation is open. */
  let open = $state<Record<string, boolean>>({});
  let list = $state<HTMLDivElement>();
  const rowOf = (id: string) => list?.querySelector<HTMLElement>(`.row[data-id="${id}"]`) ?? null;

  // The held card, in view and lit.
  let lit = $state<string | null>(null);
  $effect(() => {
    const id = focus;
    if (!id) return;
    tick().then(() => {
      rowOf(id)?.scrollIntoView({ block: "center", behavior: "instant" });
      lit = id;
    });
    const t = setTimeout(() => (lit = null), ms("emphasis") + ms("slow"));
    return () => clearTimeout(t);
  });

  // ---- Dragging ----
  let pressing: { id: string; y: number; pointer: number; timer: number } | null = null;
  /** The card following the finger: where on it the finger holds, and where the finger is. */
  let dragging = $state<{ id: string; oy: number; y: number; pointer: number } | null>(null);

  function onPress(e: PointerEvent, id: string) {
    // One card at a time: a second finger during a hold or a drag does nothing.
    if (dragging || pressing) return;
    const target = e.target as HTMLElement;
    if (target.closest(".grip")) { e.preventDefault(); startDrag(id, e.clientY, e.pointerId); return; }
    if (target.closest("button, a, input, .about")) return;
    const press = { id, y: e.clientY, pointer: e.pointerId, timer: 0 };
    press.timer = window.setTimeout(() => {
      if (pressing !== press) return;
      pressing = null;
      navigator.vibrate?.(12);
      swallowClick();
      startDrag(id, press.y, press.pointer);
    }, HOLD_MS);
    pressing = press;
  }
  /** The release that ends a hold isn't also a tap on what's under it. */
  function swallowClick() {
    const stop = (ev: Event) => { ev.preventDefault(); ev.stopPropagation(); };
    window.addEventListener("click", stop, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", stop, { capture: true }), 600);
  }
  function startDrag(id: string, y: number, pointer: number) {
    if (dragging) return;
    const el = rowOf(id);
    if (!el || !list) return;
    preview = [...arrangement.order];
    dragging = { id, oy: y - el.getBoundingClientRect().top, y, pointer };
    try { list.setPointerCapture(pointer); } catch { /* the list's own listeners still follow it */ }
    follow();
    requestAnimationFrame(edgeScroll);
  }
  /** Where the card's top would be, in the list's own pixels. */
  const wantedTop = (d: { oy: number; y: number }) => (list ? d.y - d.oy - list.getBoundingClientRect().top + list.scrollTop : 0);
  /** Where a card sits in the list's own pixels, read from its slot: the
   *  slot's flip transform never moves its layout box, so a neighbor still
   *  sliding reads where it is going, not 0. */
  const topOf = (row: HTMLElement) => (row.parentElement as HTMLElement).offsetTop;
  /** Keeps the dragged card under the finger, wherever the list has put it. */
  function follow() {
    const d = dragging, el = d && rowOf(d.id);
    if (!d || !el) return;
    el.style.transform = `translateY(${wantedTop(d) - topOf(el)}px) scale(1.02)`;
  }
  /** It goes after every other card whose middle is above its own middle. */
  function reorder() {
    const d = dragging, el = d && rowOf(d.id);
    if (!d || !el || !preview) return;
    const middle = wantedTop(d) + el.offsetHeight / 2;
    const others = preview.filter((p) => p !== d.id);
    const at = others.filter((p) => { const r = rowOf(p); return r && topOf(r) + r.offsetHeight / 2 < middle; }).length;
    const next = [...others];
    next.splice(at, 0, d.id);
    if (next.join() !== preview.join()) { preview = next; tick().then(follow); }
  }
  /** Held near the list's top or bottom edge, it scrolls. */
  let edgeSince = 0;
  function edgeScroll(now: number) {
    const d = dragging;
    if (!d || !list) { edgeSince = 0; return; }
    const box = list.getBoundingClientRect();
    const by = d.y > box.bottom - 56 ? 10 : d.y < box.top + 56 ? -10 : 0;
    if (!by) edgeSince = 0;
    else if (!edgeSince) edgeSince = now;
    else if (now - edgeSince > 150) { list.scrollTop += by; follow(); reorder(); }
    requestAnimationFrame(edgeScroll);
  }
  function onMove(e: PointerEvent) {
    if (pressing && e.pointerId === pressing.pointer && Math.abs(e.clientY - pressing.y) > 10) { clearTimeout(pressing.timer); pressing = null; }
    if (!dragging || e.pointerId !== dragging.pointer) return;
    dragging.y = e.clientY;
    follow();
    reorder();
  }
  function onRelease(e: PointerEvent) {
    if (pressing && e.pointerId === pressing.pointer) { clearTimeout(pressing.timer); pressing = null; }
    const d = dragging;
    if (!d || e.pointerId !== d.pointer) return;
    const el = rowOf(d.id), final = preview;
    dragging = null;
    preview = null;
    if (final) arrangement.move(d.id, final.indexOf(d.id));
    // From under the finger into its place.
    if (el) {
      const from = el.style.transform;
      el.style.transform = "";
      el.animate([{ transform: from }, { transform: "none" }], { duration: ms("move"), easing: EASE.out });
    }
  }
  // Once a drag is under way the finger mustn't scroll the list too.
  $effect(() => {
    const el = list;
    if (!el) return;
    const stop = (e: TouchEvent) => { if (dragging) e.preventDefault(); };
    el.addEventListener("touchmove", stop, { passive: false });
    return () => el.removeEventListener("touchmove", stop);
  });

  const heights = (id: string) => [1, 2, 3].filter((n) => n >= PANELS[id].min && n <= PANELS[id].max).map((n) => ({ id: String(n), label: n === 3 ? "Full" : `${n}/3` }));
</script>

<div class="arrange">
  <div class="list" role="list" aria-label="Arrange cards" bind:this={list} class:dragging={!!dragging}
    onpointermove={onMove} onpointerup={onRelease} onpointercancel={onRelease}>
    {#each items as item (item.key)}
      <div class="item" class:holding={item.id !== null && item.id === dragging?.id} animate:flip={{ duration: item.id === dragging?.id ? 0 : ms("move"), easing: easeOut }}>
        {#if item.id === null}
          <p class="cap pagelabel">Page {item.page + 1}</p>
        {:else}
          {@const id = item.id}
          <div class="row" role="listitem" data-id={id} class:lifted={dragging?.id === id} class:lit={lit === id}
            onpointerdown={(e) => onPress(e, id)}>
            <div class="top">
              <span class="grip" aria-hidden="true">
                <svg width="14" height="20" viewBox="0 0 14 20" fill="currentColor"><circle cx="4" cy="4" r="1.6" /><circle cx="10" cy="4" r="1.6" /><circle cx="4" cy="10" r="1.6" /><circle cx="10" cy="10" r="1.6" /><circle cx="4" cy="16" r="1.6" /><circle cx="10" cy="16" r="1.6" /></svg>
              </span>
              <!-- How much of its page it fills, in thirds. -->
              <span class="thirds" aria-label="{arrangement.size(id)} of 3">
                {#each [0, 1, 2] as n (n)}<i class:on={n < arrangement.size(id)}></i>{/each}
              </span>
              <button class="name" aria-expanded={!!open[id]} onclick={() => (open = { ...open, [id]: !open[id] })}>{PANELS[id].name}</button>
              <button class="btn small ghost" aria-label="Hide {PANELS[id].name}" onclick={() => arrangement.hide(id)}>Hide</button>
            </div>
            {#if open[id] && about[id]}
              {@const Tabs = PANELS[id].tabs}
              {@const ex = explain(about[id], PANELS[id].view?.())}
              <div class="about" transition:reveal>
                <!-- The card's own tabs, on a line as on the card's top edge. -->
                {#if Tabs}<div class="tabs"><Tabs /></div>{/if}
                <p class="for"><AboutText text={ex.for} /></p>
                {#each ex.read as line, i (i)}<p class="point"><AboutText text={line} /></p>{/each}
              </div>
            {/if}
            {#if PANELS[id].max > PANELS[id].min || PANELS[id].options}
              <div class="controls">
                {#if PANELS[id].max > PANELS[id].min}
                  <ZoomSwitch size="large" label="Height" options={heights(id)} value={String(arrangement.size(id))} onchange={(v) => arrangement.resize(id, Number(v))} />
                {/if}
                {#if PANELS[id].options}<div class="options"><PanelOptions {id} /></div>{/if}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
    <!-- Hidden cards come back at the end; or start over. -->
    <div class="end">
      {#if arrangement.hidden.length}
        <p class="cap pagelabel">Hidden</p>
        {#each arrangement.hidden as id (id)}
          <button class="add" onclick={() => arrangement.show(id)}>+ {PANELS[id].name}</button>
        {/each}
      {/if}
      <button class="reset" onclick={() => arrangement.reset()}>Back to the default</button>
    </div>
  </div>
  <div class="foot">
    <button class="donepill" onclick={ondone}>Done</button>
  </div>
</div>

<style>
  .arrange { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .list { position: relative; flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; padding: 4px 16px 16px; display: flex; flex-direction: column; gap: 8px; }
  .list::-webkit-scrollbar { display: none; }
  .pagelabel { margin: 10px 2px 0; }
  /* Where the dragged card will land: a dashed outline of its place, as on the tablet. */
  .item { border-radius: 14px; }
  .item.holding { outline: 2px dashed var(--voucher); outline-offset: -2px; background: var(--voucher-wash); }
  .row { position: relative; display: flex; flex-direction: column; gap: 10px; padding: 10px 12px 12px 6px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); user-select: none; -webkit-user-select: none; transition: border-color var(--t-base), background-color var(--t-base); }
  .row.lifted { z-index: 10; filter: drop-shadow(0 14px 28px var(--shadow-lift)); }
  .row.lit { border-color: var(--voucher); background: var(--voucher-wash); }
  .top { display: flex; align-items: center; gap: 8px; min-height: 36px; }
  /* A finger on the grip drags at once, so it never scrolls the list. */
  .grip { flex: none; width: 32px; align-self: stretch; display: flex; align-items: center; justify-content: center; color: var(--muted); touch-action: none; cursor: grab; }
  .thirds { flex: none; display: flex; flex-direction: column; gap: 2px; width: 10px; }
  .thirds i { height: 5px; border-radius: 1.5px; background: var(--line); }
  .thirds i.on { background: var(--muted); }
  .name { flex: 1; min-width: 0; padding: 0; border: 0; background: none; color: var(--ink); font: 700 15px var(--font); text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; transition: var(--press); }
  .about { display: flex; flex-direction: column; gap: 5px; padding-left: 38px; }
  .about p { margin: 0; }
  /* The open tab's fill covers the line under it (CardTab), as on the card. */
  .about .tabs { position: relative; height: 31px; margin-bottom: 6px; }
  .about .tabs::before { content: ""; position: absolute; left: 0; right: 0; bottom: 0; height: 1px; background: var(--line); }
  .about .for { font-size: 14px; line-height: 1.45; color: var(--ink); }
  .about .point { position: relative; padding-left: 13px; font-size: 13px; line-height: 1.45; color: var(--muted); }
  .about .point::before { content: ""; position: absolute; left: 2px; top: .66em; width: 4px; height: 4px; border-radius: 50%; background: var(--muted); }
  .controls { display: flex; flex-direction: column; gap: 10px; padding-left: 38px; }
  .options { display: flex; flex-wrap: wrap; gap: 10px 16px; }
  .end { display: flex; flex-direction: column; gap: 8px; margin-top: 8px; }
  .end > button { min-height: 44px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); font: 700 14px var(--font); cursor: pointer; display: flex; align-items: center; justify-content: center; padding: 0 12px; }
  .end .add { border-style: dashed; }
  .end .reset { margin-top: 8px; color: var(--muted); font-weight: 500; font-size: 13px; }
  /* Outside the list, so it stays put while the list scrolls. */
  .foot { flex: none; display: flex; justify-content: flex-end; padding: 10px 16px 6px; border-top: 1px solid var(--divider); }
  .donepill { height: 34px; padding: 0 22px; border-radius: 999px; border: 0; background: var(--voucher); color: var(--ground); font: 700 14px var(--font); box-shadow: 0 6px 18px var(--shadow); cursor: pointer; }
</style>
