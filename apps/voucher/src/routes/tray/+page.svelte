<script lang="ts">
  // The Windows tray pop-up: the Bank, a Voucher to tear, where things stand,
  // and the sources closest to their next Voucher.
  import { onMount } from "svelte";
  import { availableUpdate, checkUpdate, connection, device, installUpdate } from "$lib/device";
  import { Live } from "$lib/live.svelte";
  import VoucherStack from "$lib/components/VoucherStack.svelte";
  import { styleOf, unitOf } from "$core/sources";
  import StreakPill from "$lib/components/StreakPill.svelte";
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import { shownByNotice } from "$core/health.svelte";
  import { RULES_CHANGED } from "$core/api";
  import { LEDGER_NOTICE } from "$lib/notices";

  const live = new Live();
  /** Whether Voucher has a Ledger yet; until it does, the pop-up only offers Setup. */
  let connected = $state<boolean | null>(null);
  // Setup and reconnecting happen in the main window, not in this small pop-up.
  const openSetup = () => device("showMain", { route: "/setup" });
  /** "Reconnect" opens Setup at the Ledger step: Welcome is for a first run. */
  const reconnect = () => device("showMain", { route: "/setup?step=2" });
  onMount(() => {
    let stop = () => {};
    // Shown again (the pop-up stays loaded while hidden): ask the Ledger now
    // rather than show what it said up to 30 seconds ago, and notice a Setup
    // finished in the main window since.
    const look = () => {
      if (connected) { live.refresh(); return; }
      connection().then((c) => { if (c && !connected) stop = live.start(); connected = !!c; }, () => (connected = false));
    };
    look();
    window.addEventListener("focus", look);
    window.addEventListener(RULES_CHANGED, look);
    return () => { stop(); window.removeEventListener("focus", look); window.removeEventListener(RULES_CHANGED, look); };
  });

  // A newer Voucher. The guard installs it by itself once Voucher's windows
  // are closed; this is for updating now.
  let update = $state<{ version: string } | null>(null);
  let updating = $state(false);
  let updateError = $state("");
  onMount(() => {
    const look = async () => { update = await availableUpdate(); };
    look();
    const timer = setInterval(look, 10 * 60_000);
    return () => clearInterval(timer);
  });
  // Checking now, for a release that's out before the guard's hourly look.
  // "Up to date" shows for a few seconds, then the button comes back.
  let checking = $state(false);
  let checked = $state("");
  let checkedTimer: ReturnType<typeof setTimeout> | undefined;
  async function lookNow() {
    checking = true;
    updateError = "";
    clearTimeout(checkedTimer);
    try {
      const r = await checkUpdate();
      update = r.update;
      if (!r.update) {
        checked = r.current ? `Up to date · ${r.current}` : "Up to date";
        checkedTimer = setTimeout(() => (checked = ""), 4000);
      }
    } catch (e) {
      updateError = String(e);
    }
    checking = false;
  }
  onMount(() => () => clearTimeout(checkedTimer));
  async function runUpdate() {
    updating = true;
    updateError = "";
    try { await installUpdate(); } catch (e) { updateError = String(e); }
    updating = false;
  }

  const d = $derived(live.data);
  const mode = $derived(live.mode);
  const left = $derived(d?.unlockEndsAt ? Math.max(0, d.unlockEndsAt - live.now) : 0);
  const hm = (unix: number) => new Date(unix * 1000).toTimeString().slice(0, 5);
  const fill = $derived(mode === "curfew" ? "night" : mode === "full" ? "amber" : "on");
  // Bank cells, then salmon outlines for the Vouchers the running Unlock is using.
  const cells = $derived.by(() => {
    if (!d) return [];
    const inUse = mode === "running" ? d.unlockVouchers : 0;
    return Array.from({ length: Math.max(d.bankLimit, 1) }, (_, i) => (i < d.bank ? fill : i < d.bank + inUse ? "use" : ""));
  });
  const status = $derived.by(() => {
    if (!d) return { label: "", right: "", tone: "" };
    if (mode === "curfew") return { label: "Curfew", right: `${d.curfewStart} to ${d.curfewEnd}`, tone: "night" };
    // An Unlock still running matters more than the sick Day it runs in.
    if (mode === "running") return { label: `Unlocked · ${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")} left`, right: `locks ${hm(d.unlockEndsAt!)}`, tone: "spend" };
    if (d.sickLeft !== null) return { label: "Sick Day", right: `${d.sickLeft} left to tear`, tone: "sick" };
    if (mode === "full") {
      const lost = d.log.filter((e) => e.kind === "earned" && !e.kept);
      return { label: "Bank full", right: lost.length ? `${lost.length} lost at ${new Date(lost[0].at).toTimeString().slice(0, 5)}` : `Curfew at ${d.curfewStart}`, tone: "amber" };
    }
    return { label: "Locked", right: `Curfew at ${d.curfewStart}`, tone: "" };
  });
  const near = $derived.by(() => (d?.sources ?? [])
    .filter((s) => s.on)
    .map((s) => ({ ...styleOf(s.id), fraction: s.progress / s.every, left: `${(s.every - s.progress).toLocaleString("en-US")} ${unitOf(s.kind)}` }))
    .sort((a, b) => b.fraction - a.fraction)
    .slice(0, 4));
</script>

<div class="panel">
  <header>
    <div class="brand">
      <svg width="20" height="20" viewBox="0 0 24 22" aria-hidden="true"><path d="M3 8a2 2 0 0 0 0 4v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4a2 2 0 0 0 0-4V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2z" fill={mode === "curfew" ? "var(--night-ink)" : "var(--voucher)"} /><path d="M8.2 7.6l3.8 6.8 3.8-6.8" fill="none" stroke="var(--ground)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
      <span class="mono word">VOUCHER</span>
    </div>
    {#if d && connected}<StreakPill days={d.streakDays} />{/if}
  </header>

  {#if connected === false}
    <p class="setup">Voucher isn't connected to your Ledger yet.</p>
    <button class="btn wide" onclick={openSetup}>Set up Voucher</button>
  {:else if connected}
    <!-- The Ledger down: before its first answer, in place of the Bank; later,
         above the last answer, which may be out of date. -->
    <LedgerNotice app={LEDGER_NOTICE.app} unreachable={LEDGER_NOTICE.unreachable} {reconnect} />
    {#if live.error && !shownByNotice(live.error)}<p class="error">{live.error}</p>{/if}
    {#if d}
      <div class="bank">
        <div class="count">
          <span class="mono big {mode}">{d.bank}</span>
          <span class="of">of {d.bankLimit} in the Bank{mode === "full" ? ": full" : mode === "empty" ? ": empty" : mode === "curfew" ? ", kept overnight" : ""}</span>
        </div>
        <div class="cells" style="grid-template-columns: repeat({cells.length}, minmax(0, 1fr))">{#each cells as c}<i class={c}></i>{/each}</div>
      </div>

      <!-- The same stack as the phone and tablet: drag to tear, or Enter. -->
      <VoucherStack {mode} bank={d.bank} unlockMinutes={d.unlockMinutes} room={d.curfewRoomMinutes} sickLeft={d.sickLeft} curfewStart={d.curfewStart} curfewEnd={d.curfewEnd} ontear={live.tear} />

      <div class="status"><span class="cap {status.tone}">{status.label}</span><span class="mono right">{status.right}</span></div>

      <div class="near">
        {#each near as n}
          <div class="src">
            <span class="srcline"><span>{n.short}</span><span class="mono left">{n.left}</span></span>
            <div class="bar"><i style="width: {n.fraction * 100}%; background: {n.color}"></i></div>
          </div>
        {/each}
      </div>
    {/if}

    <!-- Why an update or a check for one failed: the button only says to try again. -->
    {#if updateError}<p class="error uperr" role="alert" title={updateError}>{updateError}</p>{/if}
    <footer>
      <div class="actions">
        <button class="btn small" onclick={() => device("showMain")}>Open Voucher</button>
        {#if update}
          <button class="btn small goal" disabled={updating} onclick={runUpdate}>
            {updating ? "Updating" : updateError ? "Try the update again" : `Update to ${update.version}`}
          </button>
        {:else}
          <button class="btn small" disabled={checking || !!checked} onclick={lookNow}>
            {checking ? "Checking" : checked || (updateError ? "Check again" : "Check for updates")}
          </button>
        {/if}
      </div>
      <button class="iconbtn small" aria-label="Rules" onclick={() => device("showMain", { route: "/rules" })}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></svg>
      </button>
    </footer>
  {/if}
</div>

<style>
  .panel { min-height: 100vh; background: var(--ground); border: 1px solid var(--line); padding: 16px; display: flex; flex-direction: column; gap: 14px; }
  header { display: flex; align-items: center; justify-content: space-between; }
  .brand { display: flex; align-items: center; gap: 8px; }
  .word { font-size: 14px; font-weight: 700; letter-spacing: .2em; }
  .bank { display: flex; flex-direction: column; gap: 8px; }
  .count { display: flex; align-items: baseline; gap: 10px; }
  .big { font-size: 44px; font-weight: 700; line-height: 1; }
  .big.full { color: var(--goal); } .big.empty { color: var(--muted); } .big.curfew { color: var(--night-ink); }
  .of { font-size: 14px; color: var(--muted); }
  .cells { display: grid; gap: 3px; }
  .cells i { height: 12px; border-radius: 3px; background: var(--line); }
  .cells i.on { background: var(--voucher); } .cells i.amber { background: var(--goal); } .cells i.night { background: var(--night); }
  .cells i.use { background: transparent; box-shadow: inset 0 0 0 2px var(--spend); }
  .status { display: flex; justify-content: space-between; align-items: center; }
  .status .cap.spend { color: var(--spend); } .status .cap.amber { color: var(--goal); } .status .cap.night { color: var(--night-ink); } .status .cap.sick { color: var(--sick); }
  .right { font-size: 12px; color: var(--muted); }
  .near { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 12px; row-gap: 10px; }
  .src { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  .srcline { display: flex; justify-content: space-between; font-size: 12px; }
  .left { color: var(--muted); }
  .actions { display: flex; gap: 8px; }
  footer { margin-top: auto; display: flex; align-items: center; justify-content: space-between; border-top: 1px solid var(--well); padding-top: 10px; }
  .error { color: var(--goal); }
  /* Small and close to its neighbours, so one line of it fits the pop-up without moving the buttons. */
  .uperr { margin: -4px 0; font-size: 12px; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  /* Not connected yet: the line and its button in the middle of the pop-up. */
  .setup { margin: auto 0 0; font-size: 14px; color: var(--muted); text-align: center; }
  .setup + .btn { margin-bottom: auto; }
</style>
