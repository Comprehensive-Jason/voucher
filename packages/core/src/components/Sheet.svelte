<script lang="ts" module>
  /** What each open sheet hands focus back to, for a sheet opened from inside another. */
  type Focusable = HTMLElement | SVGElement;
  const openers = new WeakMap<HTMLElement, Focusable | null>();
</script>

<script lang="ts">
  // Every dialog: a bottom sheet over a scrim. Tapping the scrim closes it. It
  // slides up as it opens and back down as it closes, as pages opening over
  // others do, while the scrim fades. (Global transitions, so they play
  // however the sheet is opened or closed.) On a wide screen it stays 640 px
  // wide, centred. `tone` tints it: "goal" gold for the Daily goal's moments,
  // "night" Curfew indigo for the Curfew question. `from="top"` drops it from
  // the top instead, for the sheets that add to a list: apps and sites, whose
  // text field the on-screen keyboard would cover at the bottom, and
  // calendars, to match.
  //
  // The scrim and sheet move to the end of <body>, so they cover the whole
  // screen wherever the sheet is opened from. Left in place, a sheet opened on
  // Today stays inside the dashboard's own layer (.home's isolation), and
  // anything later on the page with a position of its own, such as the
  // phone's Trends tab, paints over it.
  //
  // By keyboard it acts as a dialog: opening moves focus into the sheet
  // (onto the sheet itself, unless something in it took focus first, so a
  // phone's keyboard doesn't pop up), Tab and Shift+Tab stay inside it,
  // Escape closes it, and closing puts focus back where it was. Android's
  // Back closes it too, instead of leaving the page under it.
  import { fade, fly } from "svelte/transition";
  import { closeOnBack } from "../back";
  import { easeIn, easeOut, ms } from "../motion";
  let { onclose, tone = "default", from = "bottom", label, children }: {
    onclose: () => void;
    tone?: "default" | "goal" | "night";
    from?: "bottom" | "top";
    /** The id of the sheet's heading, for screen readers. */
    label?: string;
    children: import("svelte").Snippet;
  } = $props();
  /** Moves the sheet's layer to the end of <body>. Svelte removes a block's
   *  nodes by walking from its first marker to its last, which no longer
   *  passes through this one, so it removes itself once it has slid away. */
  function toBody(node: HTMLElement) {
    document.body.appendChild(node);
    return () => node.remove();
  }

  /** A sheet sliding away is inert, so it no longer takes Back. */
  const takeBack = (sheet: HTMLElement) => closeOnBack({ open: () => !sheet.inert, close: () => onclose() });

  const FOCUSABLE = "a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])";
  /** Reachable by Tab: a control with `tabindex="-1"` (a hidden scroll cue) isn't. */
  const tabbable = (el: HTMLElement) => el.tabIndex >= 0 && !el.closest("[aria-hidden=true]");
  /** Takes focus as the sheet opens and hands it back once it's gone,
   *  unless focus has since moved somewhere else (another sheet). */
  function holdFocus(sheet: HTMLElement) {
    // An SVG control (a chart's Day) is an opener too.
    const active = document.activeElement;
    const back: Focusable | null = active instanceof HTMLElement || active instanceof SVGElement ? active : null;
    // Opened from a button in another sheet (an insight's "Try…"), which
    // closes and takes that button with it: fall back to what opened that sheet.
    const host = back?.closest<HTMLElement>(".sheet");
    const fallback = host ? openers.get(host) ?? null : null;
    openers.set(sheet, back);
    // Where the opener sat, for when the sheet's action removes it (an
    // Experiment started from its Insights row): the nearest place still
    // there takes focus instead, at its first control.
    const trail: HTMLElement[] = [];
    for (let el = (host ? fallback : back)?.parentElement; el && el !== document.body; el = el.parentElement) trail.push(el);
    const nearest = () => {
      for (const el of trail) {
        if (!el.isConnected || el.closest(".sheet")) continue;
        const hit = [...el.querySelectorAll<HTMLElement>(FOCUSABLE)].find((c) => tabbable(c) && reachable(c));
        if (hit) return hit;
      }
      return null;
    };
    // Once the layer has moved to <body>: moving it drops any focus inside.
    queueMicrotask(() => { if (!sheet.contains(document.activeElement)) sheet.focus({ preventScroll: true }); });
    // A control that removes itself (a step's answer, a Cancel) drops focus to
    // <body>, out of reach of the sheet's own keys. Catch those keys there,
    // for the sheet on top only, and handle them as if the sheet had focus.
    const stray = (e: KeyboardEvent) => {
      // Only keys sent to <body> itself: a key sent to a control that then
      // removed itself (MarkerChips' field on Escape) was that control's.
      if (e.defaultPrevented || e.target !== document.body) return;
      if (topmost() !== sheet) return;
      sheet.focus({ preventScroll: true });
      keys(e, sheet);
    };
    document.addEventListener("keydown", stray);
    // Handed back as the sheet starts to slide away (it's inert by then, so
    // focus would otherwise sit on <body> until it's gone), or at the latest
    // once it has gone.
    let handed = false;
    const handBack = () => {
      if (handed) return;
      handed = true;
      const now = document.activeElement;
      if (now && now !== document.body && !sheet.contains(now)) return;
      // Another sheet still open (one this sheet's button opened, or the one
      // under it) keeps focus, unless the opener is inside it.
      const above = onTop(sheet);
      let to = reachable(back) ? back : reachable(fallback) ? fallback : nearest();
      if (above && !(to && above.contains(to))) to = above;
      to?.focus({ preventScroll: true });
      // The opener may still be sliding out as the sheet goes: look again once it has.
      if (to && !above) setTimeout(() => { if (handed && !onTop(sheet) && !reachable(to) && document.activeElement === document.body) nearest()?.focus({ preventScroll: true }); }, ms("move") + 100);
    };
    // Opened again while it was still sliding away: it takes focus again.
    const reopen = () => { handed = false; if (topmost() === sheet && !sheet.contains(document.activeElement)) sheet.focus({ preventScroll: true }); };
    sheet.addEventListener("outrostart", handBack);
    sheet.addEventListener("introstart", reopen);
    return () => {
      document.removeEventListener("keydown", stray);
      sheet.removeEventListener("outrostart", handBack);
      sheet.removeEventListener("introstart", reopen);
      handBack();
    };
  }
  /** Somewhere focus can actually go: on the page, shown, and not under an inert sheet. */
  const reachable = (el: Focusable | null): el is Focusable => !!el && el.isConnected && !el.closest("[inert]") && el.getClientRects().length > 0;
  /** The open sheet on top, other than this one. */
  const onTop = (sheet: HTMLElement) => [...document.querySelectorAll<HTMLElement>(".sheet[role=dialog]:not([inert])")].filter((s) => s !== sheet).pop() ?? null;
  /** The open sheet on top of all the others. */
  const topmost = () => [...document.querySelectorAll<HTMLElement>(".sheet[role=dialog]:not([inert])")].pop() ?? null;
  const onkeydown = (e: KeyboardEvent) => {
    const sheet = e.currentTarget as HTMLElement;
    // A taller sheet under another shows above its edge and can take a
    // click: its Escape and Tab belong to the sheet on top.
    const top = topmost();
    if (top && top !== sheet && !e.defaultPrevented && (e.key === "Escape" || e.key === "Tab")) {
      e.preventDefault();
      top.focus({ preventScroll: true });
      if (e.key === "Escape") top.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      return;
    }
    keys(e, sheet);
  };
  function keys(e: KeyboardEvent, sheet: HTMLElement) {
    if (e.defaultPrevented) return;
    if (e.key === "Escape") { e.preventDefault(); onclose(); return; }
    if (e.key !== "Tab") return;
    const all = [...sheet.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => tabbable(el) && el.getClientRects().length);
    if (!all.length) { e.preventDefault(); return; }
    // Wrap when nothing comes next (or before), rather than only from the
    // first or last control: focus can sit on something in the sheet that
    // isn't in the list, such as a list Chromium lets Tab reach because it scrolls.
    const active = document.activeElement;
    const at = (active instanceof HTMLElement || active instanceof SVGElement) && sheet.contains(active) ? active : sheet;
    const ahead = (el: HTMLElement) => (at.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
    const behind = (el: HTMLElement) => (at.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING) !== 0;
    if (e.shiftKey && !all.some(behind)) { e.preventDefault(); all[all.length - 1].focus(); }
    else if (!e.shiftKey && !all.some(ahead)) { e.preventDefault(); all[0].focus(); }
  }
</script>

<div class="layer" {@attach toBody}>
<div class="scrim" role="presentation" onclick={onclose} transition:fade|global={{ duration: ms("base") }}></div>
<div class="sheet {tone} {from}" role="dialog" aria-modal="true" aria-labelledby={label} tabindex="-1" {onkeydown} {@attach holdFocus} {@attach takeBack}
  in:fly|global={{ y: from === "top" ? "-100%" : "100%", opacity: 1, duration: ms("move"), easing: easeOut }}
  out:fly|global={{ y: from === "top" ? "-100%" : "100%", opacity: 1, duration: ms("move"), easing: easeIn }}>{@render children()}</div>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 10; }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 11; max-width: 640px; margin: 0 auto; max-height: 80vh; overflow-y: auto; border-radius: 24px 24px 0 0; background: var(--surface); border: 1px solid var(--line); border-bottom: 0; padding: 24px 20px calc(24px + env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: 14px; }
  .sheet:focus { outline: none; }
  .sheet.top { top: 0; bottom: auto; border-radius: 0 0 24px 24px; border-bottom: 1px solid var(--line); border-top: 0; padding: calc(16px + env(safe-area-inset-top)) 20px 20px; }
  .sheet.goal { border-color: var(--goal-line); }
  .sheet.night { background: var(--night-bg); border-color: var(--night-voucher); }
  /* One heading size for every sheet. */
  .sheet :global(h2) { margin: 0; font-size: 22px; font-weight: 700; line-height: 1.25; }
  .sheet.goal :global(h2) { color: var(--goal); }
</style>
