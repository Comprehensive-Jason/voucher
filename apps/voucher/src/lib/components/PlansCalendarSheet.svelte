<script lang="ts">
  // Picks the one calendar the Plans source reads (ADR 0024). Its timed
  // events with a place earn once they end, if the phone checked in there.
  // Listed on Android, grouped by account; elsewhere the sheet says so.
  // (`?calendars=pick` previews Android's list, `?calendars=ask` its request.)
  import { onMount } from "svelte";
  import Sheet from "$core/components/Sheet.svelte";
  import { deviceCalendars, requestCalendarAccess } from "$lib/device";
  import type { CalendarId, DeviceCalendars } from "$core/types";

  let { current, device, morning, onclose, onpick }: {
    /** The calendar the source reads, or will from the morning, as a `cal:` member. */
    current: string | null;
    /** This device: the one that will offer check-ins and report Plans. */
    device: string;
    morning: string;
    onclose: () => void;
    onpick: (member: string, name: string) => void;
  } = $props();

  const member = (c: CalendarId) => `cal:${device}|${c.account}|${c.name}`;
  /** This device's calendars; undefined while asking, null off Android. */
  let here = $state<DeviceCalendars | null | undefined>(undefined);
  async function look() { here = await deviceCalendars(); }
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
</script>

<Sheet {onclose} label="plans-cal-h">
  <h2 id="plans-cal-h">Plans calendar</h2>
  <p class="lead">Timed events with a place on this calendar earn their length once they end, if this phone checked in there. Only this phone offers check-ins. A new calendar counts from {morning}.</p>

  {#if here === undefined}
    <p class="empty">Looking for this device's calendars…</p>
  {:else if here === null}
    <div class="notice"><div class="ntext"><span class="cap">Chosen on Android</span>Pick the calendar on the phone you carry to your plans.</div></div>
  {:else if !here.granted}
    <div class="notice">
      <div class="ntext"><span class="cap">Calendar access</span>To list this device's calendars, Voucher needs to read them.</div>
      <button class="btn small fix" onclick={requestCalendarAccess}>Allow access</button>
    </div>
  {:else}
    {#if !listed.byAccount.length}<p class="empty box">This device has no calendars</p>{/if}
    {#each listed.byAccount as [account, list] (account)}
      <div class="group" role="radiogroup" aria-label={account}>
        <span class="cap account ellip">{account}</span>
        {#each list as c (member(c))}
          {@const on = current === member(c)}
          {@const shared = listed.twice.has(member(c))}
          <button class="row pressdim" role="radio" aria-checked={on} disabled={shared} onclick={() => onpick(member(c), c.name)}>
            <span class="color" style="background: {c.color ?? 'var(--muted)'}"></span>
            <span class="name ellip">{c.name}{#if shared}<span class="note">Two calendars have this name. Rename one to choose it.</span>{/if}</span>
            <span class="pick" class:on></span>
          </button>
        {/each}
      </div>
    {/each}
  {/if}
  <button class="btn small done" onclick={onclose}>Done</button>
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
  .pick { flex: none; width: 22px; height: 22px; border-radius: 50%; border: 2px solid var(--line); transition: border-color var(--t-quick), border-width var(--t-quick); }
  .pick.on { border-color: var(--voucher); border-width: 7px; }
  .done { align-self: center; min-width: 120px; }
</style>
