<script lang="ts">
  // One app from Distraction time's All apps: its hours on the Day in view,
  // the seven Days up to it, and the blocklist it's on. An app on none can be
  // added to one, or start a new one; a Focused time app and a browser (whose
  // sites are blocked instead) only show their time.
  import { goto } from "$app/navigation";
  import { ledger } from "$core/api";
  import { summary } from "$core/blocklists";
  import HourAxis from "$core/components/HourAxis.svelte";
  import Marker from "$core/components/Marker.svelte";
  import Sheet from "$core/components/Sheet.svelte";
  import { dayLabel, hoursAndMinutes, shiftDay } from "$core/time";
  import { actionFailed } from "$core/toast.svelte";
  import type { Blocklist } from "$core/types";
  import { appTime, FREE, type Standing } from "$lib/appTime.svelte";
  import { applyNow } from "$lib/device";

  let { pkg, standing, day, today, blocklists, morning, onclose }: {
    pkg: string;
    standing: Standing;
    day: string;
    today: string;
    blocklists: Record<string, Blocklist>;
    /** When a Loosening applies, such as "06:00". */
    morning: string;
    onclose: () => void;
  } = $props();

  const label = $derived(appTime.apps[pkg]?.label ?? pkg);
  const hoursOn = (d: string) => appTime.days[d]?.[pkg] ?? [];
  const sum = (hours: number[]) => hours.reduce((a, b) => a + b, 0);
  const hours = $derived(Array.from({ length: 24 }, (_, i) => hoursOn(day)[(i + 6) % 24] ?? 0));
  const week = $derived(Array.from({ length: 7 }, (_, i) => shiftDay(day, i - 6)).map((d) => ({ day: d, minutes: sum(hoursOn(d)) })));
  const most = $derived(Math.max(1, ...week.map((d) => d.minutes)));
  const total = $derived(sum(hours));
  const when = $derived(dayLabel(day, today).replace(/^(?!Today|Yesterday|Two)/, "on ").replace(/^[TY]/, (c) => c.toLowerCase()));
  const list = $derived(blocklists[standing.id]);
  const blockable = $derived(standing.id === FREE && !standing.tag && appTime.installed.has(pkg));
  const choices = $derived(Object.entries(blocklists).filter(([, l]) => l.on));

  let adding = $state(false);
  async function add(id: string) {
    adding = true;
    try {
      await ledger("POST", "/change", { BlockApp: { list: id, app: { package: pkg, label, note: null, on: true, added: true } } });
      applyNow();
    } catch (e) { actionFailed(e, "The Ledger turned this app down."); }
    adding = false;
  }
  function open(path: string) { onclose(); goto(path); }
</script>

<Sheet {onclose} label="app-title">
  <div class="head">
    <div><h2 id="app-title">{label}</h2>
      <p class="mono sub"><b>{total < 60 ? `${total} min` : hoursAndMinutes(total)}</b> {when} · {list ? `on ${list.name}` : standing.tag || "on no blocklist"}</p></div>
    <button class="iconbtn" aria-label="Close" onclick={onclose}><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 3l10 10M13 3L3 13" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg></button>
  </div>
  <div>
    <div class="hours" role="img" aria-label="Minutes in each hour, 06:00 to 06:00">
      {#each hours as m}<i style="height: {(Math.min(60, m) / 60) * 100}%; background: {standing.color}"></i>{/each}
    </div>
    <HourAxis lead={0} gap={3} />
  </div>
  <div class="week">
    {#each week as d (d.day)}
      <div title="{dayLabel(d.day, today)}: {d.minutes} min">
        <span class="mono">{!d.minutes ? "" : d.minutes < 100 ? d.minutes : hoursAndMinutes(d.minutes)}</span>
        <i style="height: {Math.max(2, (d.minutes / most) * 64)}px; background: {d.day === day ? 'var(--ink)' : standing.color}"></i>
        <span class="mono axis">{["S", "M", "T", "W", "T", "F", "S"][new Date(`${d.day}T12:00:00Z`).getUTCDay()]}</span>
      </div>
    {/each}
  </div>
  {#if list}
    <div class="lists">
      <span class="cap">On a blocklist</span>
      <div class="list"><Marker kind="source" color={list.color} /><span class="name">{list.name}</span><span class="what">{summary(list)}</span>
        <button class="btn small" onclick={() => open(`/rules/distractions/edit?id=${standing.id}`)}>Open</button></div>
    </div>
  {:else if blockable}
    {#if choices.length}<div class="lists">
      <span class="cap">Add to a blocklist</span>
      {#each choices as [id, l] (id)}
        <div class="list"><Marker kind="source" color={l.color} /><span class="name">{l.name}</span><span class="what">{summary(l)}</span>
          <button class="btn small" disabled={adding} aria-label="Add {label} to {l.name}" onclick={() => add(id)}>Add</button></div>
      {/each}
    </div>{/if}
    <button class="btn wide new" onclick={() => open(`/rules/distractions/new?app=${encodeURIComponent(pkg)}&label=${encodeURIComponent(label)}`)}>
      <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M7 1v12M1 7h12" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>New blocklist with {label}</button>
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
  .week { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 6px; align-items: end; }
  .week div { display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .week i { width: 100%; border-radius: 3px; }
  .week span { min-height: 1.2em; font-size: 11px; color: var(--muted); }
  .week .axis { color: var(--axis-ink); }
  .lists { display: flex; flex-direction: column; }
  .lists .cap { padding-bottom: 6px; }
  .list { display: grid; grid-template-columns: 14px auto minmax(0, 1fr) 64px; align-items: center; gap: 12px; min-height: 50px; border-top: 1px solid var(--divider); }
  .name { font-size: 15px; white-space: nowrap; }
  .what { font-size: 13px; color: var(--muted); text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .new { flex: none; border-style: dashed; background: none; }
</style>
