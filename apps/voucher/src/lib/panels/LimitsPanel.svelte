<script lang="ts">
  // Rules, Limits: the four numbers that set how strict Voucher is, and
  // whether work in Curfew earns. A bar moved is applied only once confirmed,
  // whichever way it went. Every Loosening shows as a pending banner,
  // with a ghost knob, until 06:00.
  import { shownByNotice } from "$core/health.svelte";
  import { actionFailed } from "$core/toast.svelte";
  import { onMount } from "svelte";
  import { sheet } from "$core/sheet.svelte";
  import { ledger, RULES_CHANGED, sameAnswer, statusNow } from "$core/api";
  import { deviceAccess, deviceAccessNow, missingProtection, onWindows, protection, protectionNow } from "$lib/device";
  import RulesNotices from "../components/RulesNotices.svelte";
  import RulesColumn from "../components/RulesColumn.svelte";
  import RulesCard from "../components/RulesCard.svelte";
  import { NOTICES_IN_HEADER } from "../notices";
  import RuleSlider from "../components/RuleSlider.svelte";
  import CurfewSlider from "../components/CurfewSlider.svelte";
  import Switch from "$core/components/Switch.svelte";
  import { hhmm, minutesOf, pendingValue, timeOf, until } from "../rules";
  import { clock } from "$core/time";
  import { reduced, reveal } from "$core/motion";
  import type { Protection, Status } from "$core/types";

  let status = $state<Status | null>(statusNow());
  let guard = $state<Protection | null>(protectionNow());
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);

  async function load() {
    try {
      { const s = await ledger<Status>("GET", "/status"); if (!sameAnswer(s, status)) status = s; }
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  /** Sends a change; false when the Ledger didn't take it. */
  async function change(body: Record<string, unknown>, then = ""): Promise<boolean> {
    try {
      const effect = await ledger<"Now" | { At: string }>("POST", "/change", body);
      // A Daily goal waits for the next Day, at Curfew's end, not for the morning boundary.
      note = effect === "Now" ? "Applied now." : `${then || "Waits"} for ${clock(effect.At, status!.settings.time_zone)}.`;
      await load();
      return true;
    } catch (e) {
      actionFailed(e, "The Ledger turned this change down.");
      return false;
    }
  }

  const curfewPending = $derived.by(() => {
    const v = status ? pendingValue(status.pending, "Curfew") : null;
    return v ? { start: minutesOf(v.start), end: minutesOf(v.end) } : null;
  });

  const missing = $derived(missingProtection(guard));

  /** When switching earning in Curfew back on takes effect, if it's waiting. */
  const earnOnAt = $derived(status?.pending.find(([c]) => (c as any).EarnInCurfew === true)?.[1] ?? null);

  // A bar let go changes nothing by itself: its knob stays there, greyed in the
  // label, until Apply. A bar is easy to brush while scrolling, and a
  // Tightening applies at once but takes until the morning to undo.
  let chosen = $state<{ UnlockMinutes: number | null; BankLimit: number | null; DailyGoal: number | null }>({ UnlockMinutes: null, BankLimit: null, DailyGoal: null });
  let curfewChosen = $state<{ start: number | null; end: number | null }>({ start: null, end: null });
  let applying = $state(false);

  /** Sends a confirmed change. What was chosen stays put if the Ledger
   *  didn't take it, as does a bar moved again meanwhile. */
  async function apply(send: () => Promise<unknown>) {
    if (applying) return;
    applying = true;
    try { await send(); } finally { applying = false; }
  }
  async function applyLimit(kind: keyof typeof chosen) {
    const v = chosen[kind];
    if (await change({ [kind]: v }) && chosen[kind] === v) chosen[kind] = null;
  }

  // A choice that wouldn't change anything any more is dropped: the rule got
  // there by itself, or what it would have cleared is no longer waiting.
  $effect(() => {
    if (!status) return;
    const s = status.settings;
    const limits = [["UnlockMinutes", s.unlock_minutes], ["BankLimit", s.bank_limit], ["DailyGoal", s.daily_goal]] as const;
    for (const [kind, value] of limits) if (chosen[kind] === (pendingValue(status.pending, kind) ?? value)) chosen[kind] = null;
    if (curfewChosen.start === (curfewPending?.start ?? minutesOf(s.curfew_start))) curfewChosen.start = null;
    if (curfewChosen.end === (curfewPending?.end ?? minutesOf(s.curfew_end))) curfewChosen.end = null;
  });

  /** A bar at the foot of the screen opens its buttons below the edge: brings them up. */
  const intoView = (e: Event) => (e.currentTarget as HTMLElement).scrollIntoView({ block: "nearest", behavior: reduced() ? "auto" : "smooth" });

  /** "Apply now" or "Apply at 06:00": when a change to what's chosen takes effect. */
  function applyLabel(waits: boolean): string {
    return waits && !status?.grace_until ? `Apply at ${hhmm(status!.settings.morning_boundary)}` : "Apply now";
  }

  // Minutes since 18:00 on the slider's track, so a knob past midnight still sorts after one before it.
  const along = (m: number) => (m - 18 * 60 + 1440) % 1440;

  /** What applying the chosen knobs asks for. A knob not moved keeps the
   *  place a waiting change already gives it, so neither is lost, unless the
   *  two would cross: then Curfew becomes what the knobs show. */
  const curfewPlan = $derived.by(() => {
    if (!status || (curfewChosen.start === null && curfewChosen.end === null)) return null;
    const now = { start: minutesOf(status.settings.curfew_start), end: minutesOf(status.settings.curfew_end) };
    const crossed = (c: { start: number; end: number }) => along(c.start) >= along(c.end);
    const shown = { start: curfewChosen.start ?? now.start, end: curfewChosen.end ?? now.end };
    const merged = { start: curfewChosen.start ?? curfewPending?.start ?? now.start, end: curfewChosen.end ?? curfewPending?.end ?? now.end };
    const to = crossed(merged) ? shown : merged;
    /** `to`'s widened knobs alone, which can apply now. */
    const wide = { start: along(to.start) < along(now.start) ? to.start : now.start, end: along(to.end) > along(now.end) ? to.end : now.end };
    const waits = wide.start !== to.start || wide.end !== to.end;
    // Of the knobs moved here, whether one widens Curfew and one narrows it.
    const widened = along(shown.start) < along(now.start) || along(shown.end) > along(now.end);
    const narrowed = along(shown.start) > along(now.start) || along(shown.end) < along(now.end);
    return {
      to, wide,
      split: !status.grace_until && waits && (wide.start !== now.start || wide.end !== now.end),
      // Rules changed elsewhere since can leave even the knobs shown crossed.
      valid: !crossed(to),
      label: widened && narrowed && !status.grace_until ? `Now and at ${hhmm(status.settings.morning_boundary)}` : applyLabel(waits && !widened),
    };
  });

  /** Sends the chosen Curfew. One request that both widens and narrows would
   *  wait as a whole, and a widening clears what waits, so the widened part
   *  goes first on its own and the rest is asked for after it. */
  async function applyCurfew() {
    const p = curfewPlan;
    if (!p?.valid) return;
    const asked = { ...curfewChosen };
    const send = (c: { start: number; end: number }, then = "") => change({ Curfew: { start: timeOf(c.start), end: timeOf(c.end) } }, then);
    /** Leaves a knob at `rest`, unless it was moved again meanwhile. */
    const leave = (rest: { start: number | null; end: number | null }) => {
      for (const k of ["start", "end"] as const) if (curfewChosen[k] === asked[k] || curfewChosen[k] === null) curfewChosen[k] = rest[k];
    };
    if (p.split && !(await send(p.wide))) return;
    if (await send(p.to, p.split ? "Widened now. The rest waits" : "")) leave({ start: null, end: null });
    // The widened part applied and cleared what waited: the rest is still there to ask for again.
    else if (p.split) leave({ start: p.to.start === p.wide.start ? null : p.to.start, end: p.to.end === p.wide.end ? null : p.to.end });
  }

  onMount(() => {
    // Fresh answers once the page has slid in ($core/sheet.svelte.ts).
    // The Protection page is opened from here, so its permissions are looked at too, ready for it.
    const cancel = sheet.afterSlide(() => { if (!deviceAccessNow()) deviceAccess(); load().then(async () => { guard = await protection(); }); });
    // A change made anywhere on Rules shows here at once.
    window.addEventListener(RULES_CHANGED, load);
    return () => { cancel(); window.removeEventListener(RULES_CHANGED, load); };
  });

  /** On the tablet each panel is a column with its own heading. */
  let { heading = false }: { heading?: boolean } = $props();
  // While a knob is dragged, or waits to be confirmed, its label shows the value it's at, greyed.
  let unlockPreview = $state<number | null>(null);
  let bankPreview = $state<number | null>(null);
  let goalPreview = $state<number | null>(null);
  let curfewPreview = $state<{ start: number; end: number } | null>(null);
  const clockOf = (m: number) => hhmm(timeOf(m));
</script>

{#snippet confirm(label: string, send: () => Promise<unknown>, clear: () => void, valid = true)}
  <div class="confirm" transition:reveal onintroend={intoView}>
    <button class="btn small" disabled={applying} onclick={clear}>Cancel</button>
    <button class="btn small primary" disabled={applying || !valid} onclick={() => apply(send)}>{label}</button>
  </div>
{/snippet}

<RulesColumn title="Limits" column={heading}>

  {#if error && !shownByNotice(error)}<p class="error">{error}</p>{/if}

  {#if !NOTICES_IN_HEADER}<RulesNotices />{/if}

  {#if status}
    {@const s = status.settings}
    <RulesCard>
      <div class="top"><span class="name">Unlock length</span><span class="mono val" class:preview={(unlockPreview ?? chosen.UnlockMinutes ?? s.unlock_minutes) !== s.unlock_minutes}>{unlockPreview ?? chosen.UnlockMinutes ?? s.unlock_minutes} min</span></div>
      <RuleSlider kind="unlock" label="Unlock length" min={5} max={30} step={5} value={s.unlock_minutes} onpreview={(v) => (unlockPreview = v)} pending={pendingValue(status.pending, "UnlockMinutes")}
        chosen={chosen.UnlockMinutes} onchoose={(v) => (chosen.UnlockMinutes = v)} />
      <div class="ends"><span>Shorter: now</span><span>Longer: at {hhmm(s.morning_boundary)}</span></div>
      {#if chosen.UnlockMinutes !== null}
        {@render confirm(applyLabel(chosen.UnlockMinutes > s.unlock_minutes), () => applyLimit("UnlockMinutes"), () => (chosen.UnlockMinutes = null))}
      {/if}
    </RulesCard>

    <RulesCard>
      <div class="top"><span class="name">Bank limit</span><span class="mono val" class:preview={(bankPreview ?? chosen.BankLimit ?? s.bank_limit) !== s.bank_limit}>{bankPreview ?? chosen.BankLimit ?? s.bank_limit}</span></div>
      <RuleSlider label="Bank limit" min={4} max={40} step={2} value={s.bank_limit} onpreview={(v) => (bankPreview = v)} pending={pendingValue(status.pending, "BankLimit")}
        chosen={chosen.BankLimit} onchoose={(v) => (chosen.BankLimit = v)} />
      <div class="ends"><span>Lower: now</span><span>Higher: at {hhmm(s.morning_boundary)}</span></div>
      {#if chosen.BankLimit !== null}
        {@render confirm(applyLabel(chosen.BankLimit > s.bank_limit), () => applyLimit("BankLimit"), () => (chosen.BankLimit = null))}
      {/if}
    </RulesCard>

    <RulesCard>
      <div class="top"><span class="name">Daily goal, for the streak</span><span class="mono val" class:preview={(goalPreview ?? chosen.DailyGoal ?? s.daily_goal) !== s.daily_goal}>{goalPreview ?? chosen.DailyGoal ?? s.daily_goal}</span></div>
      <RuleSlider kind="goal" label="Daily goal" min={1} max={30} value={s.daily_goal} onpreview={(v) => (goalPreview = v)} pending={pendingValue(status.pending, "DailyGoal")}
        chosen={chosen.DailyGoal} onchoose={(v) => (chosen.DailyGoal = v)} />
      <div class="ends"><span>Doesn't change access</span><span>Applies tomorrow</span></div>
      {#if chosen.DailyGoal !== null}
        {@render confirm(status.grace_until ? "Apply now" : "Apply tomorrow", () => applyLimit("DailyGoal"), () => (chosen.DailyGoal = null))}
      {/if}
    </RulesCard>

    <RulesCard>
      {@const curfewNow = `${hhmm(s.curfew_start)} to ${hhmm(s.curfew_end)}`}
      {@const curfewShown = `${clockOf(curfewPreview?.start ?? curfewChosen.start ?? minutesOf(s.curfew_start))} to ${clockOf(curfewPreview?.end ?? curfewChosen.end ?? minutesOf(s.curfew_end))}`}
      <div class="top"><span class="name">Curfew</span><span class="mono val" class:preview={curfewShown !== curfewNow}>{curfewShown}</span></div>
      <CurfewSlider start={minutesOf(s.curfew_start)} end={minutesOf(s.curfew_end)} pending={curfewPending} onpreview={(v) => (curfewPreview = v)}
        chosen={curfewChosen} onchoose={(knob, v) => (curfewChosen[knob] = v)} />
      <div class="hours mono"><span>18</span><span>20</span><span>22</span><span>00</span><span>02</span><span>04</span><span>06</span><span>08</span><span>10</span></div>
      <div class="ends"><span>Wider: now</span><span>Narrower: at {hhmm(s.morning_boundary)}</span></div>
      {#if curfewPlan}
        {@render confirm(curfewPlan.label, applyCurfew, () => (curfewChosen = { start: null, end: null }), curfewPlan.valid)}
      {/if}
      {@const earns = s.earn_in_curfew ?? true}
      <div class="earn">
        <span class="rowtext ptitle"><b>Work in Curfew earns</b><small class="rowsub" class:warn={!!earnOnAt}>{earnOnAt ? `On at ${hhmm(s.morning_boundary)}, ${until(earnOnAt)}` : `Off: now. On: at ${hhmm(s.morning_boundary)}`}</small></span>
        <Switch on={earns} label="Work in Curfew earns {earns ? 'on' : 'off'}" onchange={(on) => change({ EarnInCurfew: on })} />
      </div>
    </RulesCard>

    <!-- With a part off, the notice above says how to fix it; this still leads
         to each part, and to releasing this device. -->
    {#if guard}
      <RulesCard href="/rules/protection" row tone={missing ? "plain" : "good"}>
        {#if missing}
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z" /><path d="M12.5 6.5l-2 4.5h3l-2 5" /></svg>
          <span class="rowtext ptitle"><b>{missing.title}</b><small class="rowsub">Each part, and releasing this device</small></span>
        {:else}
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--voucher)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z" /><path d="M9 12l2 2 4-4" /></svg>
          <span class="rowtext ptitle"><b>Protection on</b><small class="rowsub">{onWindows ? "Voucher guard" : "Every part this phone needs"}</small></span>
        {/if}
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6" /></svg>
      </RulesCard>
    {/if}

    {#if note}<div class="note">{note}</div>{/if}
  {/if}
</RulesColumn>

<style>
  .top { display: flex; justify-content: space-between; align-items: baseline; }
  .name { font-weight: 700; }
  .val { font-size: 18px; font-weight: 700; }
  /* A value dragged to, not yet set. */
  .val.preview { color: var(--muted); }
  .ends { display: flex; justify-content: space-between; font-size: 12px; color: var(--muted); }
  /* What a moved bar asks before anything changes. */
  .confirm { display: flex; gap: 8px; scroll-margin-bottom: 14px; }
  /* It fills the row, so the padding only matters in the narrowest column (a 1000px window). */
  .confirm .primary { flex: 1; padding: 0 4px; }
  /* Curfew's hours read as a chart axis, small and dim. */
  .hours { display: flex; justify-content: space-between; font-size: var(--axis-size); color: var(--faint); }
  /* Whether work in Curfew earns: a switch row under Curfew's slider, set off by a rule. */
  .earn { display: flex; align-items: center; gap: 12px; padding-top: 12px; border-top: 1px solid var(--line); }
  .ptitle b { font-size: 14px; }
  .note { font-size: 12px; color: var(--muted); text-align: center; }
  .error { margin: 0; color: var(--danger-text); }
</style>
