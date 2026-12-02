<script lang="ts">
  // The Ledger panel: in place of the app's pages when the Ledger hasn't
  // answered once since the app opened, so no card has anything true to show.
  // It says what's wrong, since when, and offers the one action that fixes
  // it. Once anything has loaded, a later problem shows as the smaller Ledger
  // notice (LedgerNotice.svelte) and the pages stay. While it's up it asks
  // again now and then, and goes as soon as an answer comes.
  import type { Snippet } from "svelte";
  import { ledger, RULES_CHANGED } from "../api";
  import { health } from "../health.svelte";

  let { app, address = null, reconnect, brand }: {
    /** The app's name, as the panel says it. */
    app: string;
    /** The Ledger address this device uses, when known. */
    address?: string | null;
    /** Goes to where the address and access code are entered again. */
    reconnect: () => void;
    /** The app's mark, top left. */
    brand?: Snippet;
  } = $props();

  const RETRY_MS = 15_000;
  const since = $derived(health.problem ? new Date(health.problem.since).toTimeString().slice(0, 5) : "");
  const host = $derived(address?.replace(/^https?:\/\//, "").replace(/\/$/, "") ?? null);
  let trying = $state(false);

  async function retry() {
    if (trying) return;
    trying = true;
    try { await ledger("GET", "/status"); window.dispatchEvent(new Event(RULES_CHANGED)); } catch { /* the panel stays */ }
    trying = false;
  }

  type Action = { label: string; run: () => void };
  const tryAgain: Action = { label: "Try again", run: retry };
  const TEXT = $derived({
    unreachable: {
      tone: "goal", cap: `No answer since ${since}`, title: "Can't reach your Ledger",
      body: "Nothing answered at this address. Check that the Ledger is running and this device is on Tailscale, then try again.",
      first: tryAgain, second: { label: "Change address", run: reconnect } as Action | null,
    },
    access: {
      tone: "danger", cap: "Access code needed", title: "Your Ledger wants its access code again",
      body: "It answered, but turned this device's code down. That happens when the Ledger is new or its code changed.",
      first: { label: "Reconnect", run: reconnect }, second: tryAgain as Action | null,
    },
    version: {
      tone: "danger", cap: `Out of step since ${since}`, title: `Your Ledger and ${app} don't match`,
      body: `The Ledger's answers don't fit this version of ${app}. Update whichever is older, then try again.`,
      first: tryAgain, second: null as Action | null,
    },
  });

  $effect(() => {
    const timer = setInterval(retry, RETRY_MS);
    return () => clearInterval(timer);
  });
</script>

{#if health.problem}
  {@const t = TEXT[health.problem.kind]}
  <div class="screen">
    {#if brand}<div class="brand">{@render brand()}</div>{/if}
    <section class="panel {t.tone}" aria-labelledby="ledger-h" title={health.problem.detail}>
      <span class="cap tone"><svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 7V3M15 7V3M7 7h10v4a5 5 0 0 1-10 0z" /><path d="M12 16v5" /><path d="M3 3l18 18" /></svg>{t.cap}</span>
      <h1 id="ledger-h">{t.title}</h1>
      <p>{t.body}</p>
      {#if host}<div class="where"><span class="cap">Ledger</span><span class="mono">{host}</span></div>{/if}
      <div class="actions" class:one={!t.second}>
        {#if t.second}<button class="btn" disabled={trying && t.second === tryAgain} onclick={t.second.run}>{trying && t.second === tryAgain ? "Trying…" : t.second.label}</button>{/if}
        <button class="btn primary" disabled={trying && t.first === tryAgain} onclick={t.first.run}>{trying && t.first === tryAgain ? "Trying…" : t.first.label}</button>
      </div>
    </section>
  </div>
{/if}

<style>
  .screen { position: relative; min-height: 100%; box-sizing: border-box; display: flex; align-items: center; justify-content: center; padding: calc(24px + env(safe-area-inset-top)) 20px 24px; }
  .brand { position: absolute; left: 32px; top: calc(28px + env(safe-area-inset-top)); }
  .panel { width: 100%; max-width: 600px; box-sizing: border-box; display: flex; flex-direction: column; gap: 20px; padding: 36px; border-radius: 24px; background: var(--surface); border: 1px solid var(--line); }
  .panel.goal { --tone-text: var(--goal-text); }
  .panel.danger { --tone-text: var(--danger-text); }
  .tone { display: inline-flex; align-items: center; gap: 8px; color: var(--tone-text); font-size: 12px; }
  h1 { margin: 0; font-size: 32px; line-height: 1.15; font-weight: 700; }
  p { margin: 0; font-size: 16px; line-height: 1.5; color: var(--muted); }
  .where { display: flex; align-items: center; gap: 12px; padding: 14px 16px; border-radius: 14px; background: var(--raised); font-size: 15px; }
  .where .cap { color: var(--faint); }
  .actions { display: grid; grid-template-columns: auto 1fr; gap: 10px; margin-top: 4px; }
  .actions.one { grid-template-columns: 1fr; }
  .actions .btn { height: 52px; font-size: 16px; }
  @media (max-width: 480px) {
    .brand { display: none; }
    .panel { padding: 24px; }
    h1 { font-size: 26px; }
  }
</style>
