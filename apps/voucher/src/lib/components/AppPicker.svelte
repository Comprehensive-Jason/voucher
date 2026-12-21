<script lang="ts">
  // Every installed app (on Windows, every program running now and every
  // installed web app), open beside an editor on a wide screen: tap one to
  // add it. Apps already in the list show a check; apps another source
  // counts are greyed with that source's name. The list reloads on Refresh
  // and whenever Voucher's window is focused again, so a program opened
  // meanwhile shows up; on Windows a program can also be added from its file.
  // A search stays up after a tap, so several matches can be added, and is
  // cleared the next time the search box is tapped, ready for the next app.
  // Long names wrap, so they can be told apart on a tablet; a package cut
  // off in a slim pane shows whole on hover.
  import { onMount } from "svelte";
  import { samePackage } from "$core/blocklists";
  import { gameEntries, launchableApps, onWindows } from "$lib/device";
  import AppIcon from "./AppIcon.svelte";
  import RefreshButton from "./RefreshButton.svelte";
  import PickProgramButton from "./PickProgramButton.svelte";
  import { flash } from "$core/toast.svelte";

  type App = { package: string; label: string; note?: string };
  let { members, taken = {}, games = false, onadd }: {
    members: string[];
    /** Apps that can't be picked, with the name of what already has them. */
    taken?: Record<string, string>;
    /** Offer "Every game" first, as blocklists do. */
    games?: boolean;
    onadd: (app: { package: string; label: string }) => void;
  } = $props();

  let apps = $state<App[]>([]);
  let filter = $state("");
  let loading = $state(false);
  /** An app was added since the search was typed, so the next tap on the
   *  search box starts a new search. */
  let used = false;
  function add(app: App) {
    used = true;
    onadd(app);
  }
  /** On tapping the search box: clears a search already used to add an app. */
  function fresh() {
    if (!used) return;
    used = false;
    filter = "";
  }
  let ask = 0;
  /** Reloads the list; only the latest request's answer is kept. */
  function reload() {
    const mine = ++ask;
    loading = true;
    launchableApps().then((a) => {
      if (mine !== ask) return;
      apps = [...a].sort((x, y) => x.label.localeCompare(y.label));
      loading = false;
    });
  }
  onMount(() => {
    reload();
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  });
  const all = $derived<App[]>(games ? [...gameEntries, ...apps] : apps);
  const webApps = $derived(apps.filter((a) => a.package.startsWith("pwa:")).length);
  const hasMember = (pkg: string) => members.some((m) => samePackage(m, pkg));
  /** A program picked from its file: added at once, like a tap on its row. */
  function picked(app: App) {
    const owner = taken[app.package];
    if (hasMember(app.package)) flash(`${app.label} is already in the list`);
    else if (owner) flash(`${app.label} is in ${owner} already`);
    else add(app);
  }
  const shown = $derived(all.filter((a) => (a.label + a.package).toLowerCase().includes(filter.trim().toLowerCase())));
</script>

<div class="picker">
  <span class="cap">Add apps · {onWindows ? `${apps.length - webApps} running${webApps ? `, ${webApps} web` : ""}` : `${apps.length} installed`}</span>
  <div class="find">
    <input class="search" type="search" placeholder="Search apps" autocapitalize="off" autocomplete="off" bind:value={filter} onfocus={fresh} onpointerdown={fresh} oninput={() => (used = false)} />
    <RefreshButton busy={loading} label={onWindows ? "Refresh running apps" : "Refresh apps"} onclick={reload} />
    {#if onWindows}<PickProgramButton onpick={picked} />{/if}
  </div>
  <div class="list">
    {#each shown as a (a.package)}
      {@const member = hasMember(a.package)}
      {@const owner = member ? undefined : taken[a.package]}
      <button class="row pressdim" class:taken={!!owner} disabled={member || !!owner} aria-label={member ? `${a.label}, added` : owner ? `${a.label}, in ${owner}` : `Add ${a.label}`} onclick={() => add(a)}>
        <AppIcon pkg={a.package} label={a.label} size={30} />
        <span class="text" title={`${a.label}\n${owner ? `In ${owner}` : a.note ?? a.package}`}>
          <span class="name">{a.label}</span>
          <span class="sub" class:plain={!!owner || !!a.note}>{owner ? `In ${owner}` : a.note ?? a.package}</span>
        </span>
        {#if member}
          <span class="state on"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></span>
        {:else if !owner}
          <span class="state"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg></span>
        {/if}
      </button>
    {:else}
      <p class="empty">{apps.length ? "No app matches." : "The app list isn't available on this device yet."}</p>
    {/each}
  </div>
</div>

<style>
  .picker { min-height: 0; flex: 1; display: flex; flex-direction: column; gap: 10px; padding: 14px; border-radius: 16px; border: 1px solid var(--line); background: var(--surface); container-type: inline-size; }
  .find { display: flex; gap: 8px; }
  .search { flex: 1; min-width: 0; height: 44px; border-radius: 12px; border: 1px solid var(--line); background: var(--ground); color: var(--ink); padding: 0 14px; font: 500 15px var(--font); }
  .search:focus { outline: none; border-color: var(--voucher); }
  /* Two columns once there's room, scrolling inside the pane. Rows are kept
     narrow (small icon and add button) so two fit in a slim pane; long
     names wrap, mid-word if they must (program names have no spaces),
     rather than widening it, and packages are cut off. */
  .list { min-height: 0; flex: 1; overflow-y: auto; overflow-x: hidden; display: grid; grid-template-columns: minmax(0, 1fr); align-content: start; column-gap: 14px; }
  @container (min-width: 340px) { .list { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); } }
  .row { min-width: 0; display: flex; align-items: center; gap: 8px; min-height: 50px; padding: 6px 0; border: 0; border-top: 1px solid var(--divider); background: none; color: var(--ink); text-align: left; cursor: pointer; }
  .row:disabled { cursor: default; }
  .row.taken { opacity: .45; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .name { font-size: 14px; font-weight: 500; overflow-wrap: anywhere; }
  .sub { font: 500 11.5px var(--mono); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub.plain { font: 500 12px var(--font); }
  .state { width: 26px; height: 26px; flex: none; border-radius: 50%; border: 1px solid var(--line); display: grid; place-items: center; }
  .state.on { border-color: var(--voucher); background: var(--voucher); color: var(--voucher-ink); }
  .row:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; border-radius: 8px; }
  .list .empty { margin: 8px 0; }
</style>
