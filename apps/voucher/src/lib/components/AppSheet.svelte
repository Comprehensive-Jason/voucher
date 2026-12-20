<script lang="ts">
  // One app from Distraction time's All apps: its total over what was in view,
  // a bar for each Day of it (the week or month, or the seven Days up to the
  // Day), and the picked Day's hours. Tap a bar to pick its Day. Below, the
  // blocklist it's on, with a button to block it on the PC or mobile too if
  // only the other is; an app on none can be added to one, or start a new one,
  // and a browser points to the blocklists, to block its sites instead.
  import { goto } from "$app/navigation";
  import { ledger } from "$core/api";
  import { platformOf, samePackage, summary } from "$core/blocklists";
  import HourAxis from "$core/components/HourAxis.svelte";
  import Marker from "$core/components/Marker.svelte";
  import Sheet from "$core/components/Sheet.svelte";
  import { dayLabel, hoursAndMinutes, shiftDay } from "$core/time";
  import { actionFailed, flash } from "$core/toast.svelte";
  import type { Blocklist } from "$core/types";
  import { appTime, type Standing } from "$lib/appTime.svelte";
  import { applyNow } from "$lib/device";

  let { pkg, standing, day, span, today, blocklists, morning, onclose }: {
    pkg: string;
    standing: Standing;
    /** The Day it opens on. */
    day: string;
    /** The week or month in view, such as "Last week"; null in Day. */
    span: { label: string; days: string[] } | null;
    today: string;
    blocklists: Record<string, Blocklist>;
    /** When a Loosening applies, such as "06:00". */
    morning: string;
    onclose: () => void;
  } = $props();

  const label = $derived(appTime.apps[pkg].label);
  const hoursOn = (d: string) => appTime.days[d]?.[pkg] ?? [];
  const sum = (hours: number[]) => hours.reduce((a, b) => a + b, 0);
  /** The Day picked on the bars, until then the one it opened on. */
  let picked = $state<string | null>(null);
  const at = $derived(picked ?? day);
  const hours = $derived(Array.from({ length: 24 }, (_, i) => hoursOn(at)[(i + 6) % 24] ?? 0));
  const bars = $derived((span?.days ?? Array.from({ length: 7 }, (_, i) => shiftDay(day, i - 6))).map((d) => ({ day: d, minutes: sum(hoursOn(d)) })));
  const most = $derived(Math.max(1, ...bars.map((d) => d.minutes)));
  const spent = (m: number) => (m < 60 ? `${m} min` : hoursAndMinutes(m));
  const total = $derived(span ? bars.reduce((n, d) => n + d.minutes, 0) : sum(hours));
  const when = $derived(span
    ? span.label.replace(/^(?!This|Last|Week)/, "in ").replace(/^Week/, "in the week").replace(/^[TL]/, (c) => c.toLowerCase())
    : dayLabel(at, today).replace(/^(?!Today|Yesterday|Two)/, "on ").replace(/^[TY]/, (c) => c.toLowerCase()));
  const list = $derived(blocklists[standing.id]);
  const sideOf = (p: string) => (platformOf(p) === "Windows" ? "Windows" : "mobile");
  /** On no blocklist, with a package to block: also when it earns Focused time on one side only. */
  const blockable = $derived(!list && standing.open.length > 0);
  /** Where Block would act, when that's not everywhere the app is. */
  const only = $derived(standing.open.length && standing.open.length < appTime.apps[pkg].packages.length ? ` on ${sideOf(standing.open[0])}` : "");
  const choices = $derived(Object.entries(blocklists).filter(([, l]) => l.on));

  let adding = $state(false);
  async function add(id: string) {
    adding = true;
    const open = standing.open, done: string[] = [];
    try {
      for (const p of open) {
        const existing = blocklists[id]?.apps.find((a) => samePackage(a.package, p));
        await ledger("POST", "/change", { BlockApp: { list: id, app: existing ? { ...existing, on: true } : { package: p, label, note: null, on: true, added: true } } });
        done.push(p);
      }
    } catch (e) {
      // Half done is worth saying even when the Ledger can't be reached, which actionFailed would say instead.
      if (done.length) flash(`${label} is blocked on ${sideOf(done[0])}. Blocking it on ${sideOf(open[done.length])} didn't finish.`, null, { detail: String(e) });
      else actionFailed(e, "The Ledger turned this app down.");
    }
    if (done.length) applyNow();
    adding = false;
  }
  function open(path: string) { onclose(); goto(path); }
</script>

{#snippet plus()}<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M7 1v12M1 7h12" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>{/snippet}
<Sheet {onclose} label="app-title">
  <div class="head">
    <div><h2 id="app-title">{label}</h2>
      <p class="mono sub"><b>{spent(total)}</b> {when} · {list ? `on ${list.name}` : standing.tag || "on no blocklist"}</p></div>
    <button class="iconbtn" aria-label="Close" onclick={onclose}><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 3l10 10M13 3L3 13" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg></button>
  </div>
  <div>
    {#if span}<p class="mono sub picked"><b>{spent(sum(hours))}</b> {dayLabel(at, today)}</p>{/if}
    <div class="hours" role="img" aria-label="Minutes in each hour, 06:00 to 06:00">
      {#each hours as m}<i style="height: {(Math.min(60, m) / 60) * 100}%; background: {standing.color}"></i>{/each}
    </div>
    <HourAxis lead={0} gap={3} />
  </div>
  <div class="bars" class:month={bars.length > 7} style="grid-template-columns: repeat({bars.length}, minmax(0, 1fr))">
    {#each bars as d, i (d.day)}
      <button class="pressdim" aria-label="{dayLabel(d.day, today)}, {d.minutes} min" aria-pressed={d.day === at} disabled={d.day > today} onclick={() => (picked = d.day)}>
        <!-- A month's bars are too narrow for their minutes: the picked Day's are above the hours. -->
        {#if bars.length <= 7}<span class="mono">{!d.minutes ? "" : d.minutes < 100 ? d.minutes : hoursAndMinutes(d.minutes)}</span>{/if}
        <i style="height: {d.day > today ? 0 : Math.max(2, (d.minutes / most) * 64)}px; background: {d.day === at ? 'var(--ink)' : standing.color}"></i>
        <span class="mono axis">{bars.length <= 7 ? ["S", "M", "T", "W", "T", "F", "S"][new Date(`${d.day}T12:00:00Z`).getUTCDay()] : i % 7 ? "" : i + 1}</span>
      </button>
    {/each}
  </div>
  {#if list}
    <div class="lists">
      <span class="cap">On a blocklist</span>
      <div class="list"><Marker kind="source" color={list.color} /><span class="name">{list.name}</span><span class="what">{summary(list)}</span>
        <button class="btn small" onclick={() => open(`/rules/distractions/edit?id=${standing.id}`)}>Open</button></div>
    </div>
    {#if standing.open.length}
      <button class="btn wide new" disabled={adding} onclick={() => add(standing.id)}>{@render plus()}Block it on {sideOf(standing.open[0])} too</button>
    {/if}
  {:else if standing.browser}
    <div class="lists">
      <span class="cap">Block its sites instead, in a blocklist</span>
      {#each choices as [id, l] (id)}
        <div class="list"><Marker kind="source" color={l.color} /><span class="name">{l.name}</span><span class="what">{summary(l)}</span>
          <button class="btn small" aria-label="Open {l.name}" onclick={() => open(`/rules/distractions/edit?id=${id}`)}>Open</button></div>
      {/each}
    </div>
    <button class="btn wide new" onclick={() => open("/rules/distractions/new")}>{@render plus()}New blocklist</button>
  {:else if blockable}
    {#if choices.length}<div class="lists">
      <span class="cap">Add to a blocklist{only}</span>
      {#each choices as [id, l] (id)}
        <div class="list"><Marker kind="source" color={l.color} /><span class="name">{l.name}</span><span class="what">{summary(l)}</span>
          <button class="btn small" disabled={adding} aria-label="Add {label} to {l.name}" onclick={() => add(id)}>Add</button></div>
      {/each}
    </div>{/if}
    <button class="btn wide new" onclick={() => open(`/rules/distractions/new?${standing.open.map((p) => `app=${encodeURIComponent(p)}`).join("&")}&label=${encodeURIComponent(label)}`)}>
      {@render plus()}New blocklist with {label}{only}</button>
    <p class="foot">Blocked from now on, outside Unlocks. Taking it off a blocklist later waits for {morning}.</p>
  {/if}
</Sheet>

<style>
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  .head > div { min-width: 0; }
  .sub { margin: 4px 0 0; font-size: 13px; color: var(--muted); }
  .sub b { color: var(--ink); }
  .hours { height: 60px; display: grid; grid-template-columns: repeat(24, minmax(0, 1fr)); gap: 3px; align-items: end; margin: 0 0 6px 3px; border-bottom: 1px solid var(--line-strong); }
  .hours i { border-radius: 2px 2px 0 0; }
  .sub.picked { margin: 0 0 8px; }
  .bars { display: grid; gap: 6px; align-items: stretch; }
  .bars.month { gap: 2px; }
  .bars button { display: flex; flex-direction: column; align-items: center; justify-content: flex-end; gap: 4px; min-width: 0; min-height: 64px; padding: 0; border: 0; background: none; font: inherit; cursor: pointer; }
  .bars button:disabled { cursor: default; }
  .bars button:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; border-radius: 4px; }
  .bars i { width: 100%; border-radius: 3px; }
  .bars span { min-height: 1.2em; font-size: 11px; color: var(--muted); white-space: nowrap; }
  .bars .axis { color: var(--axis-ink); }
  .lists { display: flex; flex-direction: column; }
  .lists .cap { padding-bottom: 6px; }
  .list { display: grid; grid-template-columns: 14px auto minmax(0, 1fr) 64px; align-items: center; gap: 12px; min-height: 50px; border-top: 1px solid var(--divider); }
  .name { font-size: 15px; white-space: nowrap; }
  .what { font-size: 13px; color: var(--muted); text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .new { flex: none; border-style: dashed; background: none; }
</style>
