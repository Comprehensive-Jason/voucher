<script lang="ts" module>
  /** What each open sheet hands focus back to, for a sheet opened from inside another. */
  const openers = new WeakMap<HTMLElement, HTMLElement | null>();
</script>

<script lang="ts">
  // Every dialog: a bottom sheet over a scrim. Tapping the scrim closes it. It
  // slides up as it opens and back down as it closes, as pages opening over
  // others do, while the scrim fades. (Global transitions, so they play
  // however the sheet is opened or closed.) On a wide screen it stays 640 px
  // wide, centred. `tone` tints it: "goal" gold for the Daily goal's moments,
  // "night" Curfew indigo for the Curfew question. `from="top"` drops it from
  // the top instead, for a sheet with a search field: the on-screen keyboard
  // covers the bottom of the screen, and a top sheet stays clear of it.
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
  // Escape closes it, and closing puts focus back where it was.
  import { fade, fly } from "svelte/transition";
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

  const FOCUSABLE = "a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])";
  /** Takes focus as the sheet opens and hands it back once it's gone,
   *  unless focus has since moved somewhere else (another sheet). */
  function holdFocus(sheet: HTMLElement) {
    const back = document.activeElement instanceof HTMLElement ? document.activeElement : null;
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
    const nearest = () => trail.find((el) => el.isConnected && !el.closest(".sheet"))?.querySelector<HTMLElement>(FOCUSABLE) ?? null;
    // Once the layer has moved to <body>: moving it drops any focus inside.
    queueMicrotask(() => { if (!sheet.contains(document.activeElement)) sheet.focus({ preventScroll: true }); });
    // A control that removes itself (a step's answer, a Cancel) drops focus to
    // <body>, out of reach of the sheet's own keys. Catch those keys there,
    // for the sheet on top only, and handle them as if the sheet had focus.
    const stray = (e: KeyboardEvent) => {
      // Only keys sent to <body> itself: a key sent to a control that then
      // removed itself (MarkerChips' field on Escape) was that control's.
      if (e.defaultPrevented || e.target !== document.body) return;
      const open = document.querySelectorAll<HTMLElement>(".sheet[role=dialog]:not([inert])");
      if (open[open.length - 1] !== sheet) return;
      sheet.focus({ preventScroll: true });
      keys(e, sheet);
    };
    document.addEventListener("keydown", stray);
    return () => {
      document.removeEventListener("keydown", stray);
      const now = document.activeElement;
      if (now && now !== document.body && !sheet.contains(now)) return;
      const to = back?.isConnected ? back : fallback?.isConnected ? fallback : nearest();
      to?.focus({ preventScroll: true });
      // The opener may still be sliding out as the sheet goes: look again once it has.
      if (to) setTimeout(() => { if (!to.isConnected && document.activeElement === document.body) nearest()?.focus({ preventScroll: true }); }, ms("move") + 100);
    };
  }
  const onkeydown = (e: KeyboardEvent) => keys(e, e.currentTarget as HTMLElement);
  function keys(e: KeyboardEvent, sheet: HTMLElement) {
    if (e.defaultPrevented) return;
    if (e.key === "Escape") { e.preventDefault(); onclose(); return; }
    if (e.key !== "Tab") return;
    const all = [...sheet.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.getClientRects().length);
    if (!all.length) { e.preventDefault(); return; }
    const first = all[0], last = all[all.length - 1];
    if (e.shiftKey && (document.activeElement === first || document.activeElement === sheet)) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  }
</script>

<div class="layer" {@attach toBody}>
<div class="scrim" role="presentation" onclick={onclose} transition:fade|global={{ duration: ms("base") }}></div>
<div class="sheet {tone} {from}" role="dialog" aria-modal="true" aria-labelledby={label} tabindex="-1" {onkeydown} {@attach holdFocus}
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
