<script lang="ts">
  // Voucher's own blocked screen, shown when a paused app or site is opened
  // (ADR 0012). Three states: Vouchers to tear, an empty Bank, and Curfew.
  // Tearing here opens the app (or the site's browser) straight away.
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { onBackButtonPress } from "@tauri-apps/api/app";
  import { goto } from "$app/navigation";
  import { inTauri, ledger } from "$core/api";
  import { appIcon, device, deviceUsage, tear, today } from "$lib/device";
  import { blocklistColorOf, blocklistOf, siteName } from "$core/blocklists";
  import VoucherStack from "$lib/components/VoucherStack.svelte";
  import { tileTint } from "$core/palette";
  import { styleOf, unitOf } from "$core/sources";
  import { modeOf, tearLength, tearMinutes, type Blocklist, type DeviceUsage, type Status, type Today } from "$core/types";

  // Derived, not read once: a second block while this screen is open (an
  // app, then a site) reuses the page with new search params.
  const pkg = $derived(page.url.searchParams.get("pkg"));
  // Known when the app was opened from its icon; otherwise it is "This app".
  const named = $derived(page.url.searchParams.get("label"));
  // A site arrives as its entry, which may need a name (YouTube in search results).
  const label = $derived(named ? siteName(named) : "This app");
  let data = $state.raw<Today | null>(null);
  let usage = $state.raw<DeviceUsage | null>(null);
  let icon = $state<string | null>(null);
  let error = $state<string | null>(null);
  let clock = $state(new Date().toTimeString().slice(0, 5));

  const mode = $derived(data ? modeOf(data, Math.floor(Date.now() / 1000)) : "locked");
  // Each app's bar takes its blocklist's colour, as everywhere else.
  let blocklists = $state.raw<Record<string, Blocklist>>({});
  /** A tile color when the app's own icon can't be read: its blocklist's
   *  color, as on every chart, or a deep swatch by its name. */
  function tileColor(name: string): string {
    return blocklistOf(name, blocklists) ? blocklistColorOf(name, blocklists) : tileTint(name);
  }
  const most = $derived(Math.max(1, ...(usage?.attempts ?? []).map((a) => a.count)));
  // Fastest ways to earn: each switched-on source, by what it still needs.
  const fastest = $derived.by(() => (data?.sources ?? [])
    .filter((s) => s.on)
    .map((s) => ({
      name: s.kind === "tasks" ? "Tasks" : styleOf(s.id).short,
      color: s.kind === "tasks" ? styleOf("tasks").color : styleOf(s.id).color,
      fraction: s.progress / s.every,
      left: `${(s.every - s.progress).toLocaleString("en-US")} ${unitOf(s.kind)}`,
    }))
    .filter((s, i, all) => all.findIndex((x) => x.name === s.name) === i)
    .sort((a, b) => b.fraction - a.fraction)
    .slice(0, 4));

  /** Done with this block: Voucher leaves this screen too, so opening
   *  Voucher later shows Today, not this block again. */
  const leave = () => goto("/", { replaceState: true });
  // Reads and tears are numbered as they're asked: an answer asked before
  // the latest tear (or read) is dropped, so it can't put back a spent Voucher.
  let asked = 0;
  /** `quiet`: after a tear, whose outcome the page says instead of the read's failure. */
  function read(quiet = false) {
    const n = ++asked;
    today().then((t) => { if (n === asked) data = t; }).catch((e) => { if (n === asked && !quiet) error = String(e); });
  }
  // One tear at a time: a second starts from the Bank the first left.
  let tearing: Promise<unknown> = Promise.resolve();
  function onTear(count: number): Promise<boolean> {
    const run = tearing.then(() => tearOne(count));
    tearing = run;
    return run;
  }
  async function tearOne(count: number) {
    const before = data?.bank;
    let after: Today | null;
    try { after = await tear(count); } catch (e) { error = String(e); return false; }
    // The tear's answer is the newest there is: reads asked before it are
    // dropped. Torn, but the Ledger didn't answer after: the Bank shown
    // drops by the tear (from the Bank before it, so a read that already
    // shows it spent isn't debited twice) until a read asked now answers.
    ++asked;
    if (after) data = after;
    else {
      if (data) data = { ...data, bank: Math.max(0, Math.min(data.bank, (before ?? data.bank) - count)) };
      read(true);
    }
    try { if (pkg) { await device("openApp", { pkg }); leave(); } }
    catch (e) { error = after ? String(e) : "Torn, but the Ledger hasn't confirmed it yet. Open the app again in a moment."; }
    return true;
  }
  const close = (closed: boolean) => device("goHome", { closed }).then(leave, () => history.back());

  // Over a blocked app, Back goes home: the app sits right under this screen
  // (it isn't sent home first, ADR 0012), so leaving Voucher, or going back
  // to Today in it, would hand it back. Tauri gives Back to the page while
  // the page listens. A blocked site's browser has already gone back, so
  // there Back stays Voucher's own.
  const site = $derived(page.url.searchParams.has("site"));
  $effect(() => {
    if (!inTauri || site) return;
    const listening = onBackButtonPress(() => close(false));
    listening.catch(() => {});
    return () => { listening.then((l) => l.unregister()).catch(() => {}); };
  });

  // Each block: its app's icon.
  $effect(() => {
    const p = pkg;
    icon = null;
    if (p) appIcon(p).then((i) => { if (pkg === p) icon = i; });
  });
  // And the counts that now include it. Keyed on the whole address: a second
  // site in the same browser keeps the browser's pkg and changes the label.
  // Only the latest block's answers are drawn, so a slow one for the block
  // before can't land over it.
  let block = 0;
  $effect(() => {
    void page.url.search;
    const n = ++block;
    error = null;
    read();
    deviceUsage().then((u) => { if (n === block) usage = u; });
  });

  onMount(() => {
    ledger<Status>("GET", "/status").then((s) => (blocklists = s.settings.blocklists)).catch(() => {});
    const tick = setInterval(() => (clock = new Date().toTimeString().slice(0, 5)), 5000);
    return () => clearInterval(tick);
  });
</script>

{#if data && mode === "curfew"}
  <main class="night">
    <svg width="56" height="56" viewBox="0 0 24 24" fill="none" stroke="var(--night-ink)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" /></svg>
    <div class="mono bigclock">{clock}</div>
    <h1>Time to sleep.</h1>
    <p>{label} and everything else wake up at {data.curfewEnd}. Put the phone down; it will all be here in the morning.</p>
    <div class="foot">
      <button class="btn wide night" onclick={() => close(false)}>Good night</button>
      <button class="btn wide ghost" onclick={leave}>Open Voucher</button>
    </div>
  </main>
{:else}
  <main>
    <div class="head">
      <div class="appicon" style={!icon && named ? `background: ${tileColor(named)}` : ""}>
        {#if icon}<img src={icon} alt="" />
        {:else if named}<span>{label.slice(0, 1)}</span>
        {:else}<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M9 6v12M15 6v12" /></svg>{/if}
      </div>
      <h1>{label} is paused</h1>
      <p>{data && data.bank === 0
        ? "The Bank is empty. Earn a Voucher to open it, or close it and keep going."
        : data && tearMinutes(data) === 0
          ? `Curfew is about to start. Everything opens again at ${data.curfewEnd}.`
          : `Tear a Voucher to open every Distraction for ${data ? tearLength(data) : "10 minutes"}, or close it and keep going.`}</p>
    </div>

    {#if usage && usage.attempts.length}
      <div class="card">
        <div class="cap">Opened while locked today</div>
        {#each usage.attempts.slice(0, 4) as a, i}
          <div class="row">
            <div class="name ellip">{siteName(a.label)}</div>
            <div class="bar"><i style="width: {(a.count / most) * 100}%; background: {blocklistColorOf(a.label, blocklists)}"></i></div>
            <div class="mono n">{a.count}</div>
          </div>
        {/each}
      </div>
    {/if}

    {#if data}
      <div class="stack">
        <div class="bankline"><span>{data.bank} of {data.bankLimit} in the Bank</span><span>Curfew at {data.curfewStart}</span></div>
        {#if data.bank === 0}
          <div class="card">
            <div class="cap">Fastest ways to earn one</div>
            {#each fastest as f (f.name)}
              <div class="row earn">
                <div class="name ellip">{f.name}</div>
                <div class="bar"><i style="width: {f.fraction * 100}%; background: {f.color}"></i></div>
                <div class="mono left">{f.left}</div>
              </div>
            {/each}
          </div>
        {:else}
          <VoucherStack {mode} bank={data.bank} unlockMinutes={data.unlockMinutes} room={data.curfewRoomMinutes} curfewStart={data.curfewStart} curfewEnd={data.curfewEnd} ontear={onTear} />
        {/if}
      </div>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}

    <div class="foot">
      <button class="btn wide" onclick={() => close(true)}>{named ? `Close ${label}` : "Close"}</button>
      <div class="hint">{data?.bank === 0 ? "Come back when there is a Voucher to tear." : `${named ? label : "It"} opens the moment the Voucher tears.`}</div>
      <!-- Into Voucher itself, as Digital Wellbeing's pause offers its Settings.
           Nothing opens: the paused app is still paused under Voucher. -->
      <button class="btn wide ghost" onclick={leave}>Open Voucher</button>
    </div>
  </main>
{/if}

<style>
  /* On the tablet, a phone-width column in the middle, as on /locked. */
  main { min-height: 100%; max-width: 520px; margin: 0 auto; padding: calc(40px + env(safe-area-inset-top)) 20px calc(28px + env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: 22px; }
  .head { display: flex; flex-direction: column; align-items: center; gap: 14px; text-align: center; }
  /* Not `.tile`, the shared card shell, whose padding would squeeze the icon. */
  .appicon { width: 76px; height: 76px; border-radius: 22px; background: var(--line); display: flex; align-items: center; justify-content: center; color: var(--ink); font: 700 34px var(--font); overflow: hidden; }
  .appicon img { width: 100%; height: 100%; }
  h1 { margin: 0; font-size: 28px; font-weight: 700; line-height: 1.15; }
  .head p { margin: 0; font-size: 15px; color: var(--muted); line-height: 1.4; }
  .card { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 16px; display: flex; flex-direction: column; gap: 12px; }
  .row { display: grid; grid-template-columns: 84px 1fr 28px; gap: 10px; align-items: center; }
  .row.earn { grid-template-columns: 84px 1fr auto; }
  .name { font-size: 14px; font-weight: 500; }
  .n { font-size: 13px; text-align: right; }
  .left { font-size: 12px; text-align: right; color: var(--muted); }
  .stack { display: flex; flex-direction: column; gap: 10px; }
  .bankline { display: flex; justify-content: space-between; font-size: 14px; color: var(--muted); }
  .foot { margin-top: auto; display: flex; flex-direction: column; gap: 10px; width: 100%; }
  .hint { font-size: 13px; color: var(--muted); text-align: center; }
  .error { color: var(--goal); }
  main.night { max-width: none; background: var(--night-ground); color: var(--night-bright); padding: calc(120px + env(safe-area-inset-top)) 28px calc(28px + env(safe-area-inset-bottom)); align-items: center; text-align: center; gap: 18px; }
  .bigclock { font-size: 72px; font-weight: 700; line-height: 1; letter-spacing: -2px; }
  .night h1 { font-size: 30px; }
  .night p { margin: 0; font-size: 16px; color: var(--night-muted); line-height: 1.45; max-width: 300px; }
  .night .foot { max-width: 520px; }
  .btn.night { background: var(--night); border-color: transparent; color: var(--night-on); }
</style>
