<script lang="ts">
  import "$core/theme.css";
  import { page } from "$app/state";
  import NavTabs from "$lib/components/NavTabs.svelte";
  import { wide } from "$core/wide.svelte";
  import { onMount } from "svelte";
  import { goto, onNavigate } from "$app/navigation";
  import { connection, device } from "$lib/device";
  import { easeIn, easeOut, motionVars, ms } from "$core/motion";
  import { homeView } from "$lib/homeView.svelte";
  import Toast from "$core/components/Toast.svelte";
  import LedgerPanel from "$core/components/LedgerPanel.svelte";
  import { health } from "$core/health.svelte";
  import { LEDGER_NOTICE } from "$lib/notices";
  import { sheet, whenIdle } from "$core/sheet.svelte";
  import { setArrangementContext } from "$core/arrangement.svelte";
  import { arrangement } from "$lib/cards";
  import ShortcutsSheet from "$lib/components/ShortcutsSheet.svelte";
  import { onKey, shortcutsSheet } from "$lib/shortcuts.svelte";

  // Every animation's timing comes from $core/motion.ts, as CSS variables on the
  // root, set before anything draws.
  if (typeof document !== "undefined") {
    for (const part of motionVars().split("; ")) {
      const [name, value] = part.split(": ");
      document.documentElement.style.setProperty(name, value);
    }
  }

  let { children } = $props();
  // Voucher's one arrangement of its cards, for the dashboard, the phone's
  // Trends, and any card that reads its own options.
  setArrangementContext(arrangement);
  // Setup and the blocked-app screen stand alone, without the tab bar.
  const setup = $derived(page.url.pathname.startsWith("/setup"));
  /** A window or screen that never shows Today: the tray pop-up, a blocked or locked screen. */
  const small = $derived(["/blocked", "/locked", "/tray", "/pc-blocked"].some((p) => page.url.pathname.startsWith(p)));
  const alone = $derived(setup || small);
  /** The Ledger this device uses, for the Ledger panel. */
  let address = $state<string | null>(null);
  // Before the Ledger has answered once, a problem leaves every page empty:
  // the Ledger panel stands in for them (and the tab bar) until it answers.
  const cutOff = $derived(!!health.problem && !health.answered && !alone);

  /** The Android side may ask for a screen, such as the blocked-app screen.
   *  Or say Voucher was left or opened from its icon ("left"): a blocked or
   *  locked screen is then done, so Voucher shows Today instead of keeping
   *  it until Voucher is closed. Any other screen stays as it was. */
  async function followDevice() {
    const route = await device<string | null>("pendingRoute").catch(() => null);
    // A pause screen never stays in history under the next screen, so Back
    // from Today can't bring back a block that is done.
    const paused = ["/blocked", "/locked"].some((p) => page.url.pathname.startsWith(p));
    if (route === "left") {
      if (paused) goto("/", { replaceState: true });
    } else if (route) goto(route, { replaceState: paused });
  }

  onMount(() => {
    // A device that hasn't connected to a Ledger starts with setup. Not in a
    // window of its own (the tray pop-up, a blocked screen): the tray offers
    // Setup in the main window instead.
    connection().then((c) => { address = c; if (!c && !alone) goto("/setup", { replaceState: true }); });
    followDevice();
    const onVisible = () => document.visibilityState === "visible" && followDevice();
    document.addEventListener("visibilitychange", onVisible);
    // A notification's action tapped while Voucher is already in front (the
    // shade pulled down over it) never hides the page; the window only loses
    // and regains focus, so ask then too.
    window.addEventListener("focus", followDevice);
    return () => { document.removeEventListener("visibilitychange", onVisible); window.removeEventListener("focus", followDevice); };
  });
  // On a wide screen Rules is a sheet over Today: it slides up from the
  // bottom when opened and back down when left (button or back gesture).
  // Pages that open over another slide up from the bottom, and slide back
  // down when closed: Rules over Today on the tablet, and a source's or a
  // blocklist's editor, Protection, and the preview over Rules everywhere.
  const editor = (path?: string) => !!path && /^\/rules\/(sources\/group|distractions\/(edit|new)|protection|preview)/.test(path);
  onNavigate((nav) => {
    const from = nav.from?.url.pathname, to = nav.to?.url.pathname;
    // Rules sliding over the tablet's dashboard, or off it: the dashboard
    // holds still until the slide ends ($core/sheet.svelte.ts), so nothing on
    // it redraws during the slide. The safety net covers a slide that never
    // reports its end. It slides as one layer (sheetSlide, below), not as a
    // snapshot of the whole screen: the dashboard stays mounted under it, so
    // only Rules moves, which the tablet animates without stalling. That goes
    // for its editors too, so they stop here rather than slide twice.
    if (wide.on && ((from === "/" && to?.startsWith("/rules")) || (from?.startsWith("/rules") && to === "/"))) {
      sheet.start(ms("move") + 1500);
      return;
    }
    const overRules = editor(to) && !editor(from) ? "up" : editor(from) && !editor(to) ? "down" : null;
    const direction = overRules;
    if (!direction || !document.startViewTransition) return;
    document.documentElement.dataset.slide = direction;
    return new Promise((resolve) => {
      const transition = document.startViewTransition(async () => { resolve(); await nav.complete; });
      transition.finished.finally(() => delete document.documentElement.dataset.slide);
    });
  });

  // Trends is the phone's page; on a wide screen its cards are on the
  // dashboard, and there's no tab bar to leave it by. So a window widened
  // while on Trends goes to the dashboard (opened on it, trends/+page.ts does).
  $effect(() => { if (wide.on && page.url.pathname.startsWith("/trends")) goto("/", { replaceState: true }); });

  const active = $derived((page.url.pathname.split("/")[1] || "today") as "today" | "trends" | "rules");
  // Today (and on the tablet, the dashboard) lives here, not in the route: on
  // the tablet it stays mounted under Rules and its editors, so leaving them
  // (button or back gesture) shows it exactly as it was, same page of cards,
  // nothing redrawn or replayed. On the phone it's only there on "/".
  const atHome = $derived(page.url.pathname === "/");

  /** Rules over the tablet's dashboard: up from the bottom when it opens,
   *  back down when it closes. While it slides down, Svelte holds its
   *  content still, so the sheet leaves showing what it showed. */
  function sheetSlide(_node: Element, { on, leaving }: { on: boolean; leaving?: boolean }) {
    if (!on) return { duration: 0 };
    return { duration: ms("move"), easing: leaving ? easeIn : easeOut, css: (t: number) => `transform: translateY(${((1 - t) * 100).toFixed(2)}%)` };
  }
  /** Rules has slid in: the dashboard may move again, and focus leaves the
   *  covered dashboard now rather than as Rules opened. (SvelteKit's own
   *  focus reset lays the whole page out at once, in the frame the slide
   *  should start in, so the Rules button skips it with
   *  data-sveltekit-keepfocus and keeps focus until here.) Like SvelteKit,
   *  focus goes to the page itself, so the next Tab starts at the top. */
  function landed(e: Event) {
    sheet.end();
    if (!keepHome) return;
    if ((e.currentTarget as HTMLElement).contains(document.activeElement)) return;
    const root = document.body, had = root.getAttribute("tabindex");
    root.tabIndex = -1;
    root.focus({ preventScroll: true, focusVisible: false } as FocusOptions);
    if (had === null) root.removeAttribute("tabindex"); else root.setAttribute("tabindex", had);
  }
  // Going to Today waits for its screen (+layout.ts); on any other page of the
  // app it loads when there's a moment, so that wait is over before it's
  // needed, and the tablet has it under Rules.
  const Home = $derived(homeView.view);
  $effect(() => { if (!small) return whenIdle(homeView.load); });
  // If it couldn't load, Today is empty: reload the page to ask again, a few
  // times at most. Only on Today, so an edit on another page is never lost.
  $effect(() => {
    if (!atHome || !homeView.failed || homeView.gaveUp) return;
    const timer = setTimeout(() => homeView.reload(), 1000);
    return () => clearTimeout(timer);
  });
  const keepHome = $derived(atHome || (wide.on && page.url.pathname.startsWith("/rules")));
  /** Rules is over the dashboard and not sliding: the dashboard is inert,
   *  so Tab can't reach it. Switched only between the slides, never during
   *  one, and however Rules arrived (a reload, a window widened on Rules). */
  const covered = $derived(!atHome && !sheet.moving);
  /** Only the tablet's Rules is a sheet over Today. Read again as the sheet
   *  leaves, by which time the phone is already back on Today (keepHome is
   *  true there), so this must not follow keepHome or the phone's Rules
   *  would slide down over Today. */
  const overHome = $derived(wide.on && keepHome);

  /** Keyboard shortcuts ($lib/shortcuts), on every page with the app round
   *  it: not setup, the tray pop-up, or a blocked screen. */
  function keydown(e: KeyboardEvent) {
    if (!alone && !cutOff) onKey(e, wide.on);
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="screen" class:wide={wide.on}>
  {#if cutOff}
  <div class="body"><LedgerPanel app={LEDGER_NOTICE.app} {address} reconnect={LEDGER_NOTICE.reconnect}>
    {#snippet brand()}<span class="brand"><svg width="22" height="22" viewBox="0 0 24 22" aria-hidden="true"><path d="M3 8a2 2 0 0 0 0 4v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4a2 2 0 0 0 0-4V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2z" fill="var(--voucher)" /><path d="M8.2 7.6l3.8 6.8 3.8-6.8" fill="none" stroke="var(--ground)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" /></svg><span class="mono">VOUCHER</span></span>{/snippet}
  </LedgerPanel></div>
  {:else}
  <!-- Covered, the dashboard is hidden from screen readers, and made inert
       only once Rules has landed (until it starts to leave), so a keyboard
       can't reach the Voucher under it. Switching inert restyles every
       element on it, a long pause, so never while Rules slides. -->
  {#if keepHome}<div class="body home" class:under={!atHome} aria-hidden={!atHome} inert={covered}>{#if Home}<Home />{:else if homeView.gaveUp}<div class="lost"><p>Today couldn't open.</p><button class="btn small" onclick={() => homeView.reload(true)}>Try again</button></div>{/if}</div>{/if}
  {#if !atHome}<div class="body" class:over={keepHome} in:sheetSlide={{ on: overHome }} out:sheetSlide={{ on: overHome, leaving: true }} onintroend={landed} onoutroend={() => sheet.end()}>{@render children()}</div>{/if}
  {/if}
  <!-- Short messages at the spot when an action doesn't go through ($core/toast.svelte.ts). -->
  <Toast />
  {#if shortcutsSheet.open}<ShortcutsSheet onclose={() => (shortcutsSheet.open = false)} />{/if}
  {#if !wide.on && !alone && !cutOff}<NavTabs {active} />{/if}
</div>

<style>
  .screen { height: 100vh; height: 100dvh; display: flex; flex-direction: column; }
  /* Clipped, so Rules sliding up from below the window doesn't make the page
     taller for the length of the slide: on Windows that showed a scrollbar,
     which narrowed the window and laid everything out again. Clip rather
     than hidden, so the screen never becomes a scroller of its own. */
  .screen { position: relative; overflow: clip; }
  .body { flex: 1; min-height: 0; overflow-y: auto; }
  /* Rules over the dashboard: the dashboard keeps its place underneath,
     covered. It's placed the same way with or without Rules over it, so
     opening or closing Rules doesn't lay the whole dashboard out again. */
  .screen.wide .home { position: absolute; inset: 0; }
  .lost { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; color: var(--muted); }
  /* Its own layer, so nothing inside it (the Voucher stack, the pills) rises above Rules. */
  .home { isolation: isolate; }
  .brand { display: flex; align-items: center; gap: 10px; font-size: 15px; font-weight: 700; letter-spacing: .2em; }
  .body.over { position: absolute; inset: 0; z-index: 1; background: var(--ground); }
  /* Between phone and tablet widths, keep the phone layout from stretching. */
  .screen:not(.wide) .body :global(main) { max-width: 640px; margin: 0 auto; width: 100%; }
</style>
