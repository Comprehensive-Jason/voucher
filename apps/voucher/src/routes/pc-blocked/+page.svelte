<script lang="ts">
  // The PC's blocked window: "Steam is paused" after the guard closed a
  // program, or "youtube.com is paused" over a browser's blocked page.
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { device } from "$lib/device";
  import { Live } from "$lib/live.svelte";
  import { tearLength, tearMinutes } from "$core/types";
  import VoucherStack from "$lib/components/VoucherStack.svelte";

  // Known when the guard named the program; otherwise it is "This program".
  const label = $derived(page.url.searchParams.get("label") ?? "This program");
  const path = $derived(page.url.searchParams.get("path") ?? "");
  const site = $derived(page.url.searchParams.get("site") === "1");
  const away = $derived(site ? "close this tab and keep going" : "get back to work");
  const live = new Live();
  onMount(() => live.start());

  async function onTear(count: number) {
    if (!(await live.tear(count))) return false;
    // A program comes back once the guard stops closing it; a site's tab is
    // reloaded once the browser lets it through.
    // Torn either way: a program that won't open doesn't undo it, or keep
    // this window up (each call on its own; neither fails on Windows today).
    if (!site && path) await device("openApp", { pkg: path }).catch(() => {});
    await device("goHome", { closed: false, reload: site }).catch(() => {});
    return true;
  }
</script>

<main>
  <svg width="44" height="44" viewBox="0 0 24 22" aria-hidden="true"><path d="M3 8a2 2 0 0 0 0 4v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4a2 2 0 0 0 0-4V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2z" fill={live.mode === "curfew" ? "var(--night-ink)" : "var(--voucher)"} /><path d="M8.2 7.6l3.8 6.8 3.8-6.8" fill="none" stroke="var(--voucher-on)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
  <h1>{label} is paused</h1>
  {#if live.data}
    {@const d = live.data}
    <p>{live.mode === "curfew"
      ? `It's Curfew. ${label} and everything else open again at ${d.curfewEnd}.`
      : d.sickLeft === 0
        ? "This sick Day has no more to tear. The Bank keeps the rest."
        : d.bank === 0
          ? `The Bank is empty. Earn a Voucher to open it, or ${away}.`
        : tearMinutes(d) === 0
          ? `Curfew is about to start. ${label} and everything else open again at ${d.curfewEnd}.`
          : `Tear a Voucher to open every Distraction for ${tearLength(d)}, or ${away}.`}</p>
    <div class="bankline"><span>{d.bank} of {d.bankLimit} in the Bank</span><span>{live.mode === "curfew" ? `Curfew until ${d.curfewEnd}` : `Curfew at ${d.curfewStart}`}</span></div>
    <div class="voucher"><VoucherStack mode={live.mode} bank={d.bank} unlockMinutes={d.unlockMinutes} room={d.curfewRoomMinutes} sickLeft={d.sickLeft} curfewStart={d.curfewStart} curfewEnd={d.curfewEnd} ontear={onTear} /></div>
    <!-- The browser keeps its blocked page after a tear; Voucher reloads it
         until the site opens. Firefox reads its policy only as it starts
         (voucher-guard). -->
    {#if site && live.mode !== "curfew" && d.bank > 0 && d.sickLeft !== 0}<p class="hint">After the tear, the page opens by itself in a few seconds. In Firefox, restart it instead.</p>{/if}
  {/if}
  {#if live.error}<p class="error">{live.error}</p>{/if}
  <!-- A program (the guard) or web app (Voucher) is closed before this
       window opens; only a site's tab is still open behind it. -->
  <button class="btn wide" onclick={() => device("goHome", { closed: true, closeTab: site })}>{site ? "Close this tab" : "OK"}</button>
</main>

<style>
  main { min-height: 100vh; padding: 28px 30px 24px; display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; }
  h1 { margin: 0; font-size: 24px; font-weight: 700; line-height: 1.15; }
  p { margin: 0; font-size: 14px; color: var(--muted); line-height: 1.4; }
  .bankline { width: 100%; display: flex; justify-content: space-between; font-size: 13px; color: var(--muted); }
  .voucher { width: 100%; text-align: left; }
  .hint { font-size: 13px; }
  .error { color: var(--goal); }
</style>
