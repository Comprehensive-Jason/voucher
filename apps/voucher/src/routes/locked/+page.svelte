<script lang="ts">
  // Shown when one of Voucher's own settings pages was opened (its App info,
  // its Accessibility switch, Uninstall protection, or Uninstall) while this
  // device is protected: the Accessibility service sent you home from it
  // (ADR 0012). The way out is releasing the device, which waits for the
  // Morning boundary like any Loosening.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import { ledger } from "$core/api";
  import { device, deviceAccess, protection } from "$lib/device";
  import { hhmm } from "$lib/rules";
  import type { Status } from "$core/types";

  let morning = $state("06:00");

  onMount(() => {
    // Ready for Protection, so it opens drawn.
    protection();
    deviceAccess();
    ledger<Status>("GET", "/status").then((s) => (morning = hhmm(s.settings.morning_boundary))).catch(() => {});
  });
</script>

<main>
  <div class="head">
    <svg width="56" height="56" viewBox="0 0 24 24" fill="none" stroke="var(--voucher)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
    <h1>Voucher's settings are locked</h1>
    <p>That page could switch Voucher off, so it stays closed while Voucher protects this device. The rest of Settings works as usual.</p>
  </div>
  <div class="card">
    <p>To stop using Voucher here, release this device in Rules, Protection. Like any Loosening, it waits for {morning}; after that these pages open again.</p>
  </div>
  <div class="foot">
    <button class="btn wide" onclick={() => goto("/rules/protection", { replaceState: true })}>Open Protection</button>
    <button class="btn wide quiet" onclick={() => device("goHome", { closed: false }).catch(() => history.back())}>OK</button>
  </div>
</main>

<style>
  main { min-height: 100%; max-width: 520px; margin: 0 auto; padding: calc(64px + env(safe-area-inset-top)) 20px calc(28px + env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: 22px; }
  .head { display: flex; flex-direction: column; align-items: center; gap: 14px; text-align: center; }
  h1 { margin: 0; font-size: 26px; font-weight: 700; line-height: 1.15; }
  .head p { margin: 0; font-size: 15px; color: var(--muted); line-height: 1.4; }
  .card { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 16px; }
  .card p { margin: 0; font-size: 14px; line-height: 1.45; }
  .foot { margin-top: auto; display: flex; flex-direction: column; gap: 10px; width: 100%; }
  .quiet { background: none; border-color: transparent; color: var(--muted); }
</style>
