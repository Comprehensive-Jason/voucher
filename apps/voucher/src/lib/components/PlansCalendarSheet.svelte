<script lang="ts">
  // Picks the calendars the Plans source (shown as Showing up) reads (ADR 0024). Their timed
  // events with a place earn once they end, if the phone checked in there.
  // Listed on Android, grouped by account; elsewhere the sheet says so.
  // Ticks are sent together on Save: taking a calendar out applies now,
  // adding one waits for the morning.
  // (`?calendars=pick` previews Android's list, `?calendars=ask` its request.)
  import { onMount, untrack } from "svelte";
  import Sheet from "$core/components/Sheet.svelte";
  import { deviceCalendars, requestCalendarAccess } from "$lib/device";
  import type { CalendarId, DeviceCalendars } from "$core/types";

  let { chosen, morning, onclose, onsave }: {
    /** The calendars the source reads, or will from the morning, as `cal:<account>|<name>` members. */
    chosen: string[];
    morning: string;
    onclose: () => void;
    /** The whole new list, with a name for each calendar this device has. */
    onsave: (members: string[], names: Record<string, string>) => Promise<unknown>;
  } = $props();

  const member = (c: CalendarId) => `cal:${c.account}|${c.name}`;
  /** A member's calendar name: account names never hold a bar; calendar names may. */
  const nameOf = (m: string) => m.slice(4).split("|").slice(1).join("|");
  const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
  /** This device's calendars; undefined while asking, null off Android. */
  let here = $state.raw<DeviceCalendars | null | undefined>(undefined);
  let picked = $state(new Set<string>());
  let saving = $state(false);
  async function look() { here = await deviceCalendars(); }
  // Starts from the chosen ones, and takes on what's chosen or taken out elsewhere while this is open.
  let known: string[] = [];
  $effect(() => {
    const now = chosen;
    untrack(() => {
      picked = new Set([...[...picked].filter((m) => now.includes(m) || !known.includes(m)), ...now.filter((m) => !known.includes(m))]);
      known = now;
    });
  });
  onMount(() => {
    look();
    // Android answers the access request in its own dialog: look again when the app is back.
    const again = () => { if (document.visibilityState === "visible" && here && !here.granted) look(); };
    document.addEventListener("visibilitychange", again);
    const poll = setInterval(again, 2000);
    return () => { document.removeEventListener("visibilitychange", again); clearInterval(poll); };
  });

  /** Calendars by account, and the members two calendars share: the phone can't tell those apart, so neither can be chosen. */
  const listed = $derived.by(() => {
    const groups = new Map<string, CalendarId[]>();
    const twice = new Set<string>();
    for (const c of here?.granted ? here.calendars : []) {
      const list = groups.get(c.account) ?? [];
      if (!list.some((x) => x.name === c.name)) groups.set(c.account, [...list, c]);
      else twice.add(member(c));
    }
    return { byAccount: [...groups], twice };
  });
  /** Chosen calendars this device doesn't list: they stay chosen, for the phone that has them. */
  const elsewhere = $derived(here?.granted ? chosen.filter((m) => !here!.calendars.some((c) => member(c) === m)) : []);
  const changed = $derived(picked.size !== chosen.length || chosen.some((m) => !picked.has(m)));

  function toggle(m: string) {
    const next = new Set(picked);
    if (!next.delete(m)) next.add(m);
    picked = next;
  }
  async function save() {
    saving = true;
    const names = Object.fromEntries((here?.granted ? here.calendars : []).map((c) => [member(c), c.name]));
    // In the order they were chosen, new ones after.
    await onsave([...chosen.filter((m) => picked.has(m)), ...[...picked].filter((m) => !chosen.includes(m))], names);
    saving = false;
  }
</script>

<Sheet {onclose} from="top" label="plans-cal-h">
  <h2 id="plans-cal-h">Calendars for Showing up</h2>
  <p class="lead">Timed events with a place on these calendars earn once they end, from when your phone checked in there. A new calendar counts from {morning}.</p>

  {#if here === undefined}
    <p class="empty">Looking for this device's calendars…</p>
  {:else if here === null}
    <div class="notice"><div class="ntext"><span class="cap">Chosen on Android</span>Pick the calendars on the phone you carry to your plans.</div></div>
  {:else if !here.granted}
    <div class="notice">
      <div class="ntext"><span class="cap">Calendar access</span>To list this device's calendars, Voucher needs to read them.</div>
      <button class="btn small fix" onclick={requestCalendarAccess}>Allow access</button>
    </div>
  {:else}
    {#if !listed.byAccount.length}<p class="empty box">This device has no calendars</p>{/if}
    {#each listed.byAccount as [account, list] (account)}
      <div class="group" role="group" aria-label={account}>
        <span class="cap account ellip">{account}</span>
        {#each list as c (member(c))}
          {@const on = picked.has(member(c))}
          {@const shared = listed.twice.has(member(c))}
          <button class="row pressdim" role="checkbox" aria-checked={on} disabled={shared && !on} onclick={() => toggle(member(c))}>
            <span class="color" style="background: {c.color ?? 'var(--muted)'}"></span>
            <span class="name ellip">{c.name}{#if shared}<span class="note">Two calendars have this name. Rename one to choose it.</span>{/if}</span>
            <span class="tick" class:on>
              {#if on}<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{/if}
            </span>
          </button>
        {/each}
      </div>
    {/each}
    {#if elsewhere.length}
      <p class="foot">{plural(elsewhere.length, "chosen calendar")} ({elsewhere.map(nameOf).join(", ")}) {elsewhere.length === 1 ? "isn't" : "aren't"} on this device, so {elsewhere.length === 1 ? "it stays" : "they stay"} as chosen.</p>
    {/if}
  {/if}
  {#if here?.granted}
    <div class="actions">
      <button class="btn ghost" onclick={onclose}>Cancel</button>
      <button class="btn primary" disabled={!changed || saving} onclick={save}>Save</button>
    </div>
  {:else}
    <button class="btn small done" onclick={onclose}>Done</button>
  {/if}
</Sheet>

<style>
  .group { display: flex; flex-direction: column; }
  .account { padding: 4px 0 6px; text-transform: none; letter-spacing: .02em; }
  .row { display: flex; align-items: center; gap: 12px; min-height: 48px; padding: 0 2px; border: 0; border-top: 1px solid var(--well); background: none; color: var(--ink); font: 500 15px var(--font); text-align: left; cursor: pointer; transition: background-color var(--t-quick), var(--press); }
  .row:focus-visible { outline-offset: -2px; }
  .color { width: 14px; height: 14px; border-radius: 4px; flex: none; }
  .name { flex: 1; min-width: 0; }
  .row:disabled { cursor: default; color: var(--muted); }
  .note { display: block; font: 400 13px var(--font); color: var(--muted); }
  .tick { flex: none; width: 24px; height: 24px; border-radius: 7px; border: 2px solid var(--line); display: inline-flex; align-items: center; justify-content: center; color: var(--voucher-on); transition: background-color var(--t-quick), border-color var(--t-quick); }
  .tick.on { background: var(--voucher); border-color: var(--voucher); }
  .foot { margin: 0; font-size: 12px; line-height: 1.4; color: var(--muted); }
  .actions { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .done { align-self: center; min-width: 120px; }
</style>
