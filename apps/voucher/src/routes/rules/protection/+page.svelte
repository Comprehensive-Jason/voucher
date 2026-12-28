<script lang="ts">
  // Protection on this device: each part's state and how to turn it on, plus
  // releasing the device, which waits for 06:00 like any Loosening.
  import { shownByNotice } from "$core/health.svelte";
  import { actionFailed } from "$core/toast.svelte";
  import { onMount } from "svelte";
  import { ledger, statusNow } from "$core/api";
  import { type DeviceAccess, deviceAccess, deviceAccessNow, deviceCalendars, fixProtection, HEALTH_STEPS, LIVE_STEPS, locationGranted, onWindows, openAboutPhone, openHealthConnect, protection, protectionNow, protectionParts, requestCalendarAccess, requestHealth, requestLocationAccess } from "$lib/device";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import { hhmm, until } from "$lib/rules";
  import type { Protection, Status } from "$core/types";

  // Starts from the last look any screen took, so the page slides up fully
  // drawn (see statusNow). Its buttons are safe on an old copy: each names
  // only this device or a system screen.
  let guard = $state.raw<Protection | null>(protectionNow());
  /** The parts have been looked at: until then none is called on or off. */
  let checked = $state(protectionNow() !== null);
  let status = $state.raw<Status | null>(statusNow());
  let access = $state.raw<DeviceAccess | null>(deviceAccessNow());
  let error = $state<string | null>(null);
  const device = $derived(access?.device ?? "");
  /** Health Connect access, for Workout, Steps, and sleep. Android only. */
  const health = $derived(access?.health ?? null);
  /** Calendar access, for Showing up and Trends' busy time. Android only. */
  const calendars = $derived(access?.calendars ?? null);
  /** Precise location, for Showing up check-ins. Android only. */
  const located = $derived(access?.located ?? null);

  const PARTS = protectionParts();
  const released = $derived(!!status?.settings.released_devices.includes(device));
  const releasing = $derived([...(status?.pending ?? [])].reverse().find(([c]) => (c as any).ReleaseDevice === device) ?? null);

  const lookAccess = async () => { access = await deviceAccess(); };
  let asked = 0;
  /** Only the latest status shows: an earlier request answering late would
   *  bring back a release cancelled since. */
  async function loadStatus() {
    const mine = ++asked;
    try {
      const s = await ledger<Status>("GET", "/status");
      if (mine === asked) { status = s; error = null; }
    } catch (e) { if (mine === asked) error = String(e); }
  }
  /** Looks at everything at once: what's on this device shows as soon as it's
   *  known, even when the Ledger can't be reached. */
  async function load() {
    await Promise.all([
      protection().then((g) => { guard = g; checked = true; }),
      lookAccess(),
      loadStatus(),
    ]);
  }
  /** Windows: connects the guard through the administrator prompt, then looks again. */
  let connecting = $state(false);
  async function connectGuard() {
    connecting = true;
    try { await fixProtection("blocking"); } catch (e) { actionFailed(e, "The guard wasn't connected."); }
    await load();
    connecting = false;
  }
  async function send(change: Record<string, unknown>) {
    try { await ledger("POST", "/change", change); await load(); } catch (e) { actionFailed(e, "The Ledger turned this change down."); }
  }

  onMount(() => {
    load();
    const recheck = () => document.visibilityState === "visible" && load();
    document.addEventListener("visibilitychange", recheck);
    // Android answers the calendar and location requests in a dialog over the app, which may not hide it.
    const poll = setInterval(() => {
      if (onWindows || document.visibilityState !== "visible") return;
      // Only what's missing is asked again, and the rest once it's granted.
      if (calendars === false) deviceCalendars().then((c) => { if (c?.granted) lookAccess(); });
      if (located === false) locationGranted().then((g) => { if (g) lookAccess(); });
    }, 2000);
    return () => { document.removeEventListener("visibilitychange", recheck); clearInterval(poll); };
  });
</script>

<main>
  <PageHeader title="Protection" back="/rules" backLabel="Back to Rules" />
  {#if error && !shownByNotice(error)}<p class="error">{error}</p>{/if}

  <div class="list">
    {#each PARTS as p (p.part)}
      <div class="li">
        <span class="lt"><b>{p.name}</b><small>{p.what}</small></span>
        {#if p.part === "blocking" && guard?.blocking && guard.unwritten?.length}
          <span class="warnsm">Can't change sites in {guard.unwritten.join(", ")}</span>
        {:else if guard?.[p.part]}
          <span class="ok">On</span>
        {:else if !checked}
          <!-- Not known yet: a "Turn on" here would call a part that's on off. -->
        {:else if p.part === "blocking" && onWindows && guard?.unconnected}
          <button class="btn small primary" disabled={connecting} onclick={connectGuard}>{connecting ? "Connecting" : "Connect"}</button>
        {:else if p.part === "blocking" && onWindows}
          <span class="warnsm">Reinstall Voucher as an administrator</span>
        {:else}
          <button class="btn small {p.optional ? '' : 'primary'}" onclick={() => fixProtection(p.part).then(load)}>Turn on</button>
        {/if}
      </div>
    {/each}
    {#if guard?.live}
      <!-- Only while something keeps it out: most phones need nothing. -->
      <div class="li">
        <span class="lt"><b>Live notification</b><small>Optional. Shows a running Unlock in the status bar and on the lock screen. {LIVE_STEPS[guard.live]}{#if guard.live === "samsung"}{" "}<button class="link" onclick={openAboutPhone}>Open About phone</button>{/if}</small></span>
        <button class="btn small" onclick={() => fixProtection("live").then(load)}>Turn on</button>
      </div>
    {/if}
    {#if !onWindows}
      <!-- Not protection, but permissions like them, gathered here to grant after setup. -->
      <div class="li">
        <span class="lt"><b>Health Connect</b><small>{health === false ? `Optional. For Workout, Steps, and each night's sleep. ${HEALTH_STEPS} No prompt? ` : "Optional. For Workout, Steps, and each night's sleep."}{#if health === false}<button class="link" onclick={openHealthConnect}>Open Health Connect</button>{/if}</small></span>
        {#if health}
          <span class="ok">On</span>
        {:else if health === false}
          <button class="btn small" onclick={() => requestHealth().then(load)}>Connect</button>
        {/if}
      </div>
      <div class="li">
        <span class="lt"><b>Calendar access</b><small>Optional. For Showing up, and for busy time in Trends.</small></span>
        {#if calendars}
          <span class="ok">On</span>
        {:else if calendars === false}
          <button class="btn small" onclick={requestCalendarAccess}>Allow</button>
        {/if}
      </div>
      <div class="li">
        <span class="lt"><b>Precise location</b><small>Optional. For Showing up check-ins: read once when you tap Check in, never in the background.</small></span>
        {#if located}
          <span class="ok">On</span>
        {:else if located === false}
          <button class="btn small" onclick={requestLocationAccess}>Allow</button>
        {/if}
      </div>
    {/if}
  </div>

  {#if !onWindows}
    <div class="card"><p>Until this device is released, Voucher's own settings pages (its App info, its Accessibility switch, and Uninstall protection) send you home. If Voucher ever stops working properly, restarting the phone in safe mode turns it off.</p></div>
  {:else}
    <div class="card"><p>On Windows an administrator can stop any service, the guard included. If you use this PC as an administrator, stopping the guard can't be prevented, only seen: it shows in the Log as a Gap. Using Windows from a standard account, with a separate administrator account, makes it hold.</p></div>
  {/if}

  {#if status && access}
    <div class="cap">This device · <span class="mono">{device}</span></div>
    <div class="card">
      {#if released}
        <p>Released: Voucher no longer blocks here. To remove it, open Settings, Apps, Voucher, and uninstall. To keep it instead:</p>
        <button class="btn wide" onclick={() => send({ KeepDevice: device })}>Keep protecting this device</button>
      {:else if releasing}
        <p class="warn">Releases at {hhmm(status.settings.morning_boundary)}, {until(releasing[1])}. Until then everything stays as it is.</p>
        <button class="btn wide" onclick={() => send({ KeepDevice: device })}>Cancel the release</button>
      {:else}
        <p>Releasing lets Voucher stop blocking here and stop guarding its settings, so it can be turned off and uninstalled. Like any Loosening, it waits for {hhmm(status.settings.morning_boundary)}.</p>
        <button class="btn wide danger" onclick={() => send({ ReleaseDevice: device })}>Release this device at {hhmm(status.settings.morning_boundary)}</button>
      {/if}
    </div>
  {/if}
</main>


<style>
  main { padding: 0 20px 12px; display: flex; flex-direction: column; gap: 12px; }
  .list { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 0 14px; }
  .li { display: flex; align-items: center; gap: 12px; min-height: 72px; border-top: 1px solid var(--well); padding: 8px 0; }
  .li:first-child { border-top: 0; }
  .lt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .lt b { font-size: 15px; }
  .lt small { font-size: 12px; color: var(--muted); line-height: 1.35; }
  .warnsm { font-size: 12px; color: var(--goal); max-width: 130px; text-align: right; }
  .link { border: 0; padding: 0; background: none; color: var(--voucher); font: inherit; text-decoration: underline; }
  .ok { font-size: 13px; font-weight: 700; color: var(--voucher); }
  .card { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 12px 14px; display: flex; flex-direction: column; gap: 12px; }
  .card p { margin: 0; font-size: 14px; line-height: 1.45; color: var(--muted); }
  .card p.warn { color: var(--goal); }
  .error { margin: 0; color: var(--danger-text); }
</style>
