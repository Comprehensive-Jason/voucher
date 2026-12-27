<script lang="ts">
  // First-run setup, five steps: welcome, connect to the Ledger, protection,
  // sources, and blocklists and limits. While the Ledger's setup is open,
  // every change applies at once; "Start Voucher" closes it for good. A second
  // device joining a Ledger that is already set up sees its real rules, and
  // its changes follow the usual waits.
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { ledger } from "$core/api";
  import { connect, connection, device, fixProtection, HEALTH_STEPS, onWindows, openAppInfo, protection, protectionParts, requestHealth } from "$lib/device";
  import { appTime } from "$lib/appTime.svelte";
  import { forgetKept } from "$lib/kept";
  import { insights } from "$core/insights/store.svelte";
  import { notes } from "$core/notes.svelte";
  import Switch from "$core/components/Switch.svelte";
  import TokenSheet from "$lib/components/TokenSheet.svelte";
  import { compareSources, isSite, memberName, needsToken, serviceOf, styleOf } from "$core/sources";
  import { hhmm, minutesOf, timeOf } from "$lib/rules";
  import { platformOf, summary } from "$core/blocklists";
  import type { Protection, Status } from "$core/types";

  const STEPS = 5;
  /** Each step's name, under its bar on a wide screen. */
  const NAMES = ["Welcome", "Ledger", "Protection", "Sources", "Blocklists"];
  // "Finish setup" (lib/components/SetupNotice.svelte) opens at Protection, with ?step=3,
  // and the Ledger notice's "Reconnect" at the Ledger, with ?step=2.
  // Only as far as Protection: later steps need the Ledger's answer first.
  let step = $state(Math.min(3, Math.max(1, Math.trunc(Number(page.url.searchParams.get("step"))) || 1)));
  let status = $state.raw<Status | null>(null);
  let guard = $state.raw<Protection | null>(null);
  let health = $state(false);
  let url = $state("");
  let code = $state("");
  let keyStart = $state<string | null>(null);
  /** The address and code this device last connected with. Its saved code
   *  isn't shown, so after a restart the code field is empty. */
  let connectedWith = $state<{ url: string; code: string } | null>(null);
  /** The fields as connect() sends them: an address without its last slash. */
  const typed = $derived({ url: url.trim().replace(/\/+$/, ""), code: code.trim() });
  let busy = $state(false);
  /** The fields still say what this device is connected with: Continue, not Connect. */
  const connected = $derived(!busy && !!status && !!connectedWith && typed.url === connectedWith.url && typed.code === connectedWith.code);
  let error = $state<string | null>(null);
  /** Why a switch on Sources or Blocklists didn't change, shown under it. */
  let changeError = $state<string | null>(null);
  /** The last switch's change waits for 06:00, so the switch still shows what applies until then. */
  let changeWaits = $state(false);
  /** Brings a refusal shown below a long list into view, so a switch near the top doesn't look silent. */
  const intoView = (node: HTMLElement) => node.scrollIntoView({ block: "nearest" });
  /** Why connecting the guard failed, shown on the Protection step only. */
  let guardError = $state<string | null>(null);
  let tokenFor = $state<string | null>(null);
  // Step 5's limits, edited here and sent with "Start Voucher".
  const DEFAULTS = { unlock: 10, bank: 24, goal: 16, start: 22 * 60, end: 6 * 60 };
  let limits = $state({ ...DEFAULTS });

  const settingUp = $derived(!!status && !status.setup_complete);
  /** Joining a Ledger already set up: whether a loosening waits, which it doesn't in the first two Days. */
  const setUpNote = $derived(status?.grace_until
    ? "This Ledger was set up recently: for now every change still applies at once."
    : "This Ledger is already set up: anything that loosens a rule waits for 06:00.");

  /** Reads the Ledger's answer; false when it couldn't. */
  /** Step 5's limits as the Ledger last gave them, to tell a field edited here from one left alone. */
  let given = { ...DEFAULTS };
  /** Reads the Ledger's answer and its limits into step 5's fields. Not
   *  [fresh] (a switch's refresh), a field edited here keeps its edit. */
  async function load(fresh = true) {
    try {
      take(await ledger<Status>("GET", "/status"), fresh);
      error = null;
      return true;
    } catch (e) { error = String(e); return false; }
  }

  /** Takes a Ledger answer, and its limits into step 5's fields: every
   *  field when [fresh], otherwise only those not edited here. */
  function take(answer: Status, fresh: boolean) {
    status = answer;
    const s = answer.settings;
    const now = { unlock: s.unlock_minutes, bank: s.bank_limit, goal: s.daily_goal, start: minutesOf(s.curfew_start), end: minutesOf(s.curfew_end) };
    const keys = Object.keys(now) as (keyof typeof now)[];
    limits = fresh ? now : Object.fromEntries(keys.map((k) => [k, limits[k] === given[k] ? now[k] : limits[k]])) as typeof now;
    given = now;
  }

  /** Applies changes: at once during setup, otherwise as ordinary requests.
   *  True when the Ledger queued any of them for 06:00. */
  async function apply(changes: Record<string, unknown>[], finish = false) {
    if (settingUp) {
      take(await ledger<Status>("POST", "/setup", { changes, finish }), false);
      return false;
    }
    let queued = false;
    for (const c of changes) if ((await ledger<"Now" | { At: string }>("POST", "/change", c)) !== "Now") queued = true;
    await load(false);
    return queued;
  }

  /** A switch on Sources or Blocklists: says why when the Ledger turns it down. */
  async function toggle(change: Record<string, unknown>) {
    // A new round of switches clears the last round's note; switches tapped
    // while others still wait add to it, whichever answers last.
    if (!switching) { changeError = null; changeWaits = false; }
    switching++;
    try { if (await apply([change])) changeWaits = true; } catch (e) { changeError = String(e); }
    switching--;
  }
  /** Switches still waiting for the Ledger: the step holds until they answer, so a refusal shows beside them. */
  let switching = $state(0);

  async function doConnect() {
    busy = true;
    error = null;
    const sent = typed;
    try {
      keyStart = await connect(url, code);
      // Only this Ledger's answer may enable Continue, never the last one's.
      status = null;
      forgetKept(); notes.forget(); insights.forget(); appTime.forget();
      if (await load()) connectedWith = sent;
    } catch (e) { error = String(e); }
    // On Windows connecting also asked an administrator to connect the guard.
    await checkGuard();
    busy = false;
  }

  /** One step of the Bank limit on Rules' grid (4 to 40 in twos): a limit off
   *  it lands on it, and a step away from the grid leaves it as it is. */
  function bankStep(bank: number, by: 1 | -1) {
    if (by > 0) return bank >= 40 ? bank : Math.max(4, Math.floor(bank / 2) * 2 + 2);
    return bank <= 4 ? bank : Math.min(40, Math.ceil(bank / 2) * 2 - 2);
  }

  /** Enter in the address or the code does what the step's main button would: Connect, or Continue once connected. */
  function onEnter(e: KeyboardEvent) {
    if (e.key !== "Enter") return;
    if (connected) step = 3;
    else if (!busy && url.trim()) doConnect();
  }

  /** Windows: asks an administrator again to connect the guard. */
  async function connectGuard() {
    busy = true;
    guardError = null;
    try { await fixProtection("blocking"); } catch (e) { guardError = String(e); }
    await checkGuard();
    busy = false;
  }

  async function checkGuard() {
    guard = await protection();
    health = await device<boolean>("healthGranted").catch(() => health);
  }

  async function start() {
    // Curfew's ends edited here and on another device can meet: never send a Curfew that never ends.
    if (curfewMeets) return;
    busy = true;
    try {
      const s = status!.settings;
      const changes: Record<string, unknown>[] = [];
      if (limits.unlock !== s.unlock_minutes) changes.push({ UnlockMinutes: limits.unlock });
      if (limits.bank !== s.bank_limit) changes.push({ BankLimit: limits.bank });
      if (limits.goal !== s.daily_goal) changes.push({ DailyGoal: limits.goal });
      if (limits.start !== minutesOf(s.curfew_start) || limits.end !== minutesOf(s.curfew_end)) {
        changes.push({ Curfew: { start: timeOf(limits.start), end: timeOf(limits.end) } });
      }
      await apply(changes, true);
      // Read the finished setup once more, so Today's notices start from it.
      await load();
      goto("/", { replaceState: true });
    } catch (e) { error = String(e); }
    busy = false;
  }

  const requiredLeft = $derived(protectionParts().filter((p) => !p.optional && !guard?.[p.part]).length);
  const wrap = (m: number) => (m + 1440) % 1440;
  /** A Curfew edge moved by `by` minutes, unless that lands on the other
   *  edge: like Rules' Curfew slider, Curfew keeps at least 30 minutes rather
   *  than closing into a whole day with nothing ever unlocking. */
  /** Curfew's ends edited here and on another device can meet: a Curfew that never ends isn't sent. */
  const curfewMeets = $derived(limits.start === limits.end);
  const curfewEdge = (m: number, by: number, other: number) => (wrap(m + by) === other ? m : wrap(m + by));

  onMount(() => {
    // The permissions don't wait for the Ledger, which may be slow or down.
    connection().then((existing) => {
      if (existing) { url = existing; connectedWith = typed; load(); }
    });
    checkGuard();
    // Coming back from a system settings screen: check the permissions again.
    // Some dialogs (Keep running's battery prompt) never hide the page; the
    // window only loses and regains focus, so check then too.
    const recheck = () => document.visibilityState === "visible" && checkGuard();
    document.addEventListener("visibilitychange", recheck);
    window.addEventListener("focus", recheck);
    return () => { document.removeEventListener("visibilitychange", recheck); window.removeEventListener("focus", recheck); };
  });

  // Each step opens at its top, not where the last one was scrolled to, and
  // without the last step's note about a switch.
  let top: HTMLElement;
  $effect(() => {
    void step;
    changeError = null;
    changeWaits = false;
    for (let el: HTMLElement | null = top; el; el = el.parentElement) el.scrollTop = 0;
  });
</script>

<main bind:this={top}>
  <header>
    <div class="brand">
      <svg width="22" height="22" viewBox="0 0 24 22" aria-hidden="true"><path d="M3 8a2 2 0 0 0 0 4v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4a2 2 0 0 0 0-4V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2z" fill="var(--voucher)" /><path d="M8.2 7.6l3.8 6.8 3.8-6.8" fill="none" stroke="var(--ground)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
      <span class="mono word">VOUCHER</span>
    </div>
    <div class="cap">Step {step} of {STEPS}</div>
  </header>
  <div class="progress">{#each NAMES as name, i}<div class="seg" class:on={i < step} class:now={i === step - 1}><i></i><span>{name}</span></div>{/each}</div>

  {#if step === 1}
    <div class="intro">
      <h1>Screen time you earn.</h1>
      <p>Voucher keeps your Distractions paused until you have done something worth a break.</p>
    </div>
    <div class="points">
      {#each [["Earn", "Finished tasks, workouts, reading, and focused time each count toward a Voucher."],
              ["Tear", `Tear a Voucher off the stack to open every Distraction for ${status ? `${status.settings.unlock_minutes} minutes` : "one Unlock"}.`],
              ["Sleep", "During Curfew nothing can be unlocked. Your Bank is kept for the morning."]] as [title, text], i}
        <div class="point"><div class="mono num">{i + 1}</div><div><div class="ptitle">{title}</div><div class="ptext">{text}</div></div></div>
      {/each}
    </div>
    <div class="foot"><div class="actions"><button class="pri" onclick={() => (step = 2)}>Set it up</button></div></div>

  {:else if step === 2}
    <div class="intro">
      <h1>Connect to your Ledger</h1>
      <p>The Ledger keeps your Bank and signs every Unlock. Enter the address it listens on, over Tailscale.</p>
    </div>
    <div class="fields">
    <label class="field">
      <span class="cap">Ledger address</span>
      <input class="mono" placeholder="http://100.x.y.z:8787" autocapitalize="off" autocomplete="off" bind:value={url} onkeydown={onEnter} />
    </label>
    <label class="field">
      <span class="cap">Access code</span>
      <input class="mono" placeholder="VCHR-XXXX-XXXX-XXXX-XXXX" autocapitalize="characters" autocomplete="off" bind:value={code} onkeydown={onEnter} />
      <span class="fieldhint">In the Ledger's data folder as access.code, or its first-run log. Leave empty if your Ledger has none.</span>
    </label>
    </div>
    {#if keyStart && connected}
      <div class="okline"><span class="ok">Connected</span><span class="muted">Key starts <span class="mono">{keyStart}</span>: it should match the start of the Ledger's public.key.</span></div>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="foot">
      <div class="actions">
        <button class="back" onclick={() => (step = 1)}>Back</button>
        {#if connected}
          <button class="pri" onclick={() => (step = 3)}>Continue</button>
        {:else}
          <button class="pri" disabled={busy || !url.trim()} onclick={doConnect}>{busy ? "Connecting" : "Connect"}</button>
        {/if}
      </div>
    </div>

  {:else if step === 3}
    <div class="intro">
      <h1>Let Voucher do its job</h1>
      <p>{onWindows ? "One part keeps Voucher working on this PC." : "Four permissions are needed. Notifications are optional, and Health Connect is only for workouts, steps, and sleep."}</p>
    </div>
    <div class="list">
      {#each protectionParts() as p (p.part)}
        <div class="li">
          <span class="lt"><b>{p.name}</b><small>{p.what}</small></span>
          {#if guard?.[p.part as keyof Protection]}
            <span class="ok"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5 9-10" /></svg>Granted</span>
          {:else if p.part === "blocking" && onWindows && guard?.unconnected}
            <button class="sm" disabled={busy} onclick={connectGuard}>{busy ? "Connecting" : "Connect"}</button>
          {:else if p.part === "blocking" && onWindows}
            <span class="hintsm">Reinstall Voucher as an administrator</span>
          {:else}
            <button class={p.optional ? "sm out" : "sm"} onclick={() => fixProtection(p.part as keyof Protection).then(checkGuard)}>Grant</button>
          {/if}
        </div>
      {/each}
      {#if !onWindows}
      <div class="li">
        <span class="lt"><b>Health Connect</b><small>Optional. Needed for Workout, Steps, and sleep.{health ? "" : ` ${HEALTH_STEPS}`}</small></span>
        {#if health}<span class="ok">Connected</span>{:else}<button class="sm out" onclick={async () => (health = await requestHealth())}>Connect</button>{/if}
      </div>
      {/if}
    </div>
    {#if guardError && !guard?.blocking}<p class="error">{guardError}</p>{/if}
    <!-- Opened from "Finish setup" while the Ledger can't answer: Continue waits for it. -->
    {#if !status && error}<p class="error">{error} <button class="link" onclick={() => load()}>Try again</button></p>{/if}
    {#if !onWindows && guard && !guard.blocking}
      <p class="note">Is Voucher's switch greyed out under Accessibility? Android does that for apps installed from a file. Open <button class="link" onclick={openAppInfo}>Voucher's App info</button>, tap the ⋮ menu, then Allow restricted settings, and try again.</p>
    {/if}
    <div class="foot">
      <div class="hint">{requiredLeft ? `${requiredLeft} required permission${requiredLeft === 1 ? "" : "s"} still to grant` : "All set"}</div>
      <div class="actions"><button class="back" onclick={() => (step = 2)}>Back</button><button class="pri" disabled={requiredLeft > 0 || !status} onclick={() => (step = 4)}>Continue</button></div>
      {#if requiredLeft > 0}<button class="skip" disabled={!status} onclick={() => (step = 4)}>Continue without blocking for now</button>{/if}
    </div>

  {:else if step === 4 && status}
    <div class="intro">
      <h1>What earns a Voucher?</h1>
      <p>Switch on what counts. You can add more later in Rules.</p>
    </div>
    <!-- Only the kinds this Ledger has: an older one may have no Steps. -->
    {#each [["Task counters", "tasks"], ["Workout", "workout"], ["Steps", "steps"], ["Showing up", "plans"], ["Focused time", "focus"]].filter(([, kind]) => Object.values(status?.settings.sources ?? {}).some((s) => s.kind === kind)) as [title, kind]}
      <div class="cap">{title}</div>
      <div class="list">
        {#each Object.entries(status.settings.sources).filter(([, s]) => s.kind === kind).sort(([a, x], [b, y]) => compareSources({ id: a, name: x.name || a }, { id: b, name: y.name || b })) as [id, s] (id)}
          {@const style = styleOf(id)}
          <div class="li">
            <span class="dot" style="background: {style.color}"></span>
            <span class="lt"><b>{style.name}</b><!-- What counts on this device: its own apps or programs, and sites. -->{#if kind === "focus"}<small>{s.packages.filter((p) => isSite(p) || (platformOf(p) === "Windows") === onWindows).map((p) => memberName(p, s.labels)).join(", ")}</small>{/if}</span>
            <Switch on={s.on} label={style.name} onchange={(on) => toggle({ Source: { id, on, every: s.every } })} />
          </div>
          <!-- Each task service in the group signs in on its own. -->
          {#if kind === "tasks"}
            {#each s.packages as service (service)}
              <div class="li sub">
                <span class="lt">{serviceOf(service).name}</span>
                {#if needsToken(status.source_errors[service])}
                  <button class="sm out" onclick={() => (tokenFor = service)}>Connect</button>
                {:else}<span class="ok">Connected</span>{/if}
              </div>
            {/each}
          {/if}
        {/each}
      </div>
    {/each}
    {#if changeError}<p class="error" use:intoView>{changeError}</p>{:else if changeWaits}<p class="hint" use:intoView>That change waits for 06:00. Until then the switch shows the rule in force.</p>{/if}
    <div class="foot">
      {#if !settingUp}<div class="hint">{setUpNote}</div>{/if}
      <div class="actions"><button class="back" disabled={switching > 0} onclick={() => (step = 3)}>Back</button><button class="pri" disabled={switching > 0} onclick={() => (step = 5)}>Continue</button></div>
    </div>

  {:else if step === 5 && status}
    <div class="intro">
      <h1>What should stay paused?</h1>
      <p>Pick blocklists and check the starting limits.</p>
    </div>
    <div class="list">
      {#each Object.entries(status.settings.blocklists).sort(([a, x], [b, y]) => (x.name || a).localeCompare(y.name || b)) as [id, list] (id)}
        <div class="li">
          <span class="dot" style="background: {list.color}"></span>
          <span class="lt"><b>{list.name}</b><small>{summary(list)}</small></span>
          <Switch on={list.on} label={list.name} onchange={(on) => toggle({ BlocklistOn: { id, on } })} />
        </div>
      {/each}
    </div>
    <div class="list">
      <!-- The same ranges and steps as Rules' Limits. -->
      {#each [
        { name: "Unlock length", value: `${limits.unlock} min`, down: () => (limits.unlock = Math.max(5, limits.unlock - 5)), up: () => (limits.unlock = Math.min(30, limits.unlock + 5)) },
        { name: "Bank limit", value: `${limits.bank}`, down: () => (limits.bank = bankStep(limits.bank, -1)), up: () => (limits.bank = bankStep(limits.bank, 1)) },
        { name: "Daily goal", value: `${limits.goal}`, down: () => (limits.goal = Math.max(1, limits.goal - 1)), up: () => (limits.goal = Math.min(30, limits.goal + 1)) },
        { name: "Curfew starts", value: hhmm(timeOf(limits.start)), down: () => (limits.start = curfewEdge(limits.start, -30, limits.end)), up: () => (limits.start = curfewEdge(limits.start, 30, limits.end)) },
        { name: "Curfew ends", value: hhmm(timeOf(limits.end)), down: () => (limits.end = curfewEdge(limits.end, -30, limits.start)), up: () => (limits.end = curfewEdge(limits.end, 30, limits.start)) },
      ] as row (row.name)}
        <div class="li">
          <span class="lt"><b>{row.name}</b></span>
          <button class="step" aria-label="Less {row.name}" onclick={row.down}>−</button>
          <span class="mono val">{row.value}</span>
          <button class="step" aria-label="More {row.name}" onclick={row.up}>+</button>
        </div>
      {/each}
    </div>
    {#if changeError}<p class="error" use:intoView>{changeError}</p>{:else if changeWaits}<p class="hint" use:intoView>That change waits for 06:00. Until then the switch shows the rule in force.</p>{/if}
    {#if curfewMeets}<p class="error">Curfew can't start when it ends. Move one end.</p>{/if}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="foot">
      <div class="hint">{settingUp ? "Set these freely now. For two days after setup every change still applies at once; then anything that loosens a rule waits for 06:00." : setUpNote}</div>
      <div class="actions"><button class="back" disabled={switching > 0} onclick={() => (step = 4)}>Back</button><button class="pri" disabled={busy || switching > 0 || curfewMeets} onclick={start}>Start Voucher</button></div>
    </div>
  {/if}
</main>

{#if tokenFor}
  <TokenSheet source={tokenFor} onclose={() => (tokenFor = null)} onsaved={() => { tokenFor = null; load(false); }} />
{/if}

<style>
  /* A phone-width column; on a wide screen, a wider one (below). */
  main { min-height: 100%; width: 100%; max-width: 560px; margin: 0 auto; padding: calc(28px + env(safe-area-inset-top)) 20px calc(24px + env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: 16px; }
  header { display: flex; align-items: center; justify-content: space-between; }
  .brand { display: flex; align-items: center; gap: 8px; }
  .word { font-size: 15px; font-weight: 700; letter-spacing: .2em; }
  .progress { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 6px; }
  .seg { display: flex; flex-direction: column; gap: 8px; }
  .seg i { height: 4px; border-radius: 2px; background: var(--line); }
  .seg.on i { background: var(--voucher); }
  .seg span { display: none; font-size: 13px; color: var(--faint); }
  .seg.now span { color: var(--ink); }
  .intro { display: flex; flex-direction: column; gap: 8px; padding-top: 8px; }
  h1 { margin: 0; font-size: 26px; font-weight: 700; line-height: 1.15; }
  .intro p { margin: 0; font-size: 15px; color: var(--muted); line-height: 1.4; }
  .points { display: flex; flex-direction: column; gap: 18px; padding-top: 12px; }
  .point { display: flex; gap: 14px; align-items: flex-start; }
  .num { width: 32px; height: 32px; border-radius: 10px; background: var(--voucher-wash); color: var(--voucher); font-size: 15px; font-weight: 700; display: flex; align-items: center; justify-content: center; flex-shrink: 0; }
  .ptitle { font-size: 16px; font-weight: 700; }
  .ptext { font-size: 14px; color: var(--muted); line-height: 1.4; margin-top: 3px; }
  .foot { margin-top: auto; display: flex; flex-direction: column; gap: 10px; }
  .actions { display: grid; grid-template-columns: auto 1fr; gap: 10px; }
  .actions > :only-child { grid-column: 1 / -1; }
  .back { min-height: 52px; padding: 0 22px; border-radius: 14px; border: 1px solid var(--line); background: none; color: var(--ink); font: 700 16px var(--font); }
  .pri { min-height: 52px; width: 100%; border-radius: 14px; border: 0; background: var(--voucher); color: var(--voucher-on); font: 700 16px var(--font); }
  .pri:disabled { background: var(--line); color: var(--muted); }
  .skip { min-height: 44px; border: 0; background: none; color: var(--muted); font: 500 13px var(--font); text-decoration: underline; }
  .hint { font-size: 13px; color: var(--muted); text-align: center; line-height: 1.4; }
  .note { margin: 0; font-size: 13px; line-height: 1.45; color: var(--muted); }
  .link { border: 0; padding: 0; background: none; color: var(--voucher); font: inherit; text-decoration: underline; }
  .list { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 0 14px; }
  .li { display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 10px 0; border-top: 1px solid var(--well); }
  .li:first-child { border-top: 0; }
  .li.sub { min-height: 44px; padding-left: 26px; font-size: 14px; }
  .lt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .lt b { font-size: 15px; }
  .lt small { font-size: 12px; color: var(--muted); line-height: 1.3; }
  .dot { width: 10px; height: 10px; border-radius: 50%; flex-shrink: 0; }
  .hintsm { font-size: 12px; color: var(--goal); max-width: 120px; text-align: right; }
  .ok { display: flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 700; color: var(--voucher); flex-shrink: 0; }
  .sm { height: 36px; padding: 0 14px; border-radius: 10px; border: 0; background: var(--voucher); color: var(--voucher-on); font: 700 13px var(--font); flex-shrink: 0; }
  .sm.out { background: none; border: 1px solid var(--line-strong); color: var(--ink); }
  .step { width: 36px; height: 36px; border-radius: 10px; border: 1px solid var(--line); background: none; color: var(--ink); font: 700 18px var(--font); }
  .val { min-width: 64px; text-align: center; font-size: 15px; font-weight: 700; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .field input { height: 48px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); padding: 0 14px; font-size: 15px; }
  .field input:focus { outline: none; border-color: var(--voucher); }
  .fieldhint { font-size: 12px; color: var(--muted); line-height: 1.4; }
  .okline { display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .muted { color: var(--muted); }
  .error { margin: 0; color: var(--goal); font-size: 13px; }
  .fields { display: flex; flex-direction: column; gap: 16px; }
  /* A tablet or a desktop window ($core/wide.svelte.ts): a wider column, the
     steps named, the two fields side by side, Back and the next step at either end. */
  @media (min-width: 1000px) {
    main { max-width: 960px; padding: calc(40px + env(safe-area-inset-top)) 40px calc(40px + env(safe-area-inset-bottom)); gap: 24px; }
    .seg span { display: block; }
    .intro { padding-top: 48px; gap: 14px; }
    h1 { font-size: 44px; line-height: 1.1; }
    .intro p { max-width: 640px; font-size: 18px; line-height: 1.5; }
    .fields { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 20px; align-items: start; }
    .foot { padding-top: 20px; border-top: 1px solid var(--line); }
    .actions { display: flex; justify-content: space-between; }
    .actions .pri { width: 320px; margin-left: auto; }
    .hint { text-align: left; }
  }
</style>
