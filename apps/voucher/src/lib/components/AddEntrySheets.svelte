<script lang="ts">
  // The two "Add" sheets for a blocklist or source group: pick installed apps,
  // or type a site. Source groups (`counting`) leave out "Every game", and
  // show apps and sites another group already counts as not pickable.
  // The app sheet drops from the top, so the keyboard never covers the
  // search or the list, and keeps one height while the search narrows. Taps
  // only mark apps; nothing is added until the Add button, so a stray tap
  // while scrolling adds nothing. The app list reloads on Refresh and whenever
  // Voucher's window is focused again, keeping what's already marked. A
  // search stays up after a tap, so several matches can be marked, and is
  // cleared the next time the search box is tapped, ready for the next app.
  import { gameEntries, launchableApps, onWindows } from "$lib/device";
  import Sheet from "$core/components/Sheet.svelte";
  import AppIcon from "./AppIcon.svelte";
  import RefreshButton from "./RefreshButton.svelte";
  import PickProgramButton from "./PickProgramButton.svelte";
  import { flash } from "$core/toast.svelte";
  import { domainOf, isDomain, samePackage } from "$core/blocklists";

  type App = { package: string; label: string; note?: string };
  let { mode, onapps, onsite, onclose, games = true, members = [], taken = {}, counting = false, refuse }: {
    /** "allow" adds an Allowed site to a blocklist: one kept open inside the sites it blocks. */
    mode: "app" | "site" | "allow" | null;
    onapps: (apps: { package: string; label: string }[]) => void;
    onsite?: (site: string) => void;
    onclose: () => void;
    games?: boolean;
    /** Apps already in the list, shown checked and not pickable again. */
    members?: string[];
    /** Apps and sites (`site:<domain>`) that can't be picked, with the name of what already has them. */
    taken?: Record<string, string>;
    /** Adding to a source group, which counts a site's time rather than blocking it. */
    counting?: boolean;
    /** Why a site can't be added, or null if it can. */
    refuse?: (domain: string) => string | null;
  } = $props();

  let apps = $state<App[]>([]);
  let filter = $state("");
  let picked = $state<App[]>([]);
  let site = $state("");
  let loading = $state(false);
  /** An app was marked since the search was typed, so the next tap on the
   *  search box starts a new search. */
  let used = false;
  /** On tapping the search box: clears a search already used to mark an app. */
  function fresh() {
    if (!used) return;
    used = false;
    filter = "";
  }
  let ask = 0;
  /** Reloads the app list; only the latest request's answer is kept. */
  function reload() {
    const mine = ++ask;
    loading = true;
    launchableApps().then((a) => {
      if (mine !== ask) return;
      // Keep programs picked from their files, which needn't be running.
      const extra = apps.filter((x) => isPicked(x.package) && !a.some((y) => y.package === x.package));
      apps = [...a, ...extra].sort((x, y) => x.label.localeCompare(y.label));
      loading = false;
    });
  }
  const hasMember = (pkg: string) => members.some((m) => samePackage(m, pkg));
  /** A program picked from its file: listed if it wasn't, and marked. */
  function pickedFile(app: App) {
    if (hasMember(app.package)) { flash(`${app.label} is already in the list`); return; }
    if (taken[app.package]) { flash(`${app.label} is in ${taken[app.package]} already`); return; }
    if (!apps.some((a) => a.package === app.package)) apps = [...apps, app].sort((x, y) => x.label.localeCompare(y.label));
    if (!isPicked(app.package)) picked = [...picked, app];
    filter = "";
  }
  $effect(() => {
    if (mode !== "app") return;
    filter = ""; picked = []; used = false;
    reload();
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  });
  const all = $derived<App[]>(games ? [...gameEntries, ...apps] : apps);
  const shown = $derived(all.filter((a) => (a.label + a.package).toLowerCase().includes(filter.trim().toLowerCase())));
  const isPicked = (p: string) => picked.some((a) => a.package === p);
  /** Unmarking keeps the search, since it's usually fixing a tap in it. */
  const toggle = (a: App) => {
    if (isPicked(a.package)) picked = picked.filter((x) => x.package !== a.package);
    else { picked = [...picked, a]; used = true; }
  };
  const confirm = () => { if (picked.length) onapps(picked.map(({ package: p, label }) => ({ package: p, label }))); };
  const domain = $derived(domainOf(site));
  const owner = $derived(taken[`site:${domain}`]);
  const refusal = $derived(owner ? `Already in ${owner}` : isDomain(domain) ? refuse?.(domain) ?? null : null);
  const valid = $derived(isDomain(domain) && !refusal);
  /** The Add button, or Enter in the field. */
  const addSite = () => { if (valid) { onsite?.(domain); site = ""; } };
</script>

{#if mode === "app"}
  <Sheet {onclose} from="top" label="add-app-title">
    <div class="head">
      <h2 id="add-app-title">Add apps</h2>
      <button class="btn ghost" onclick={onclose}>Close</button>
      <button class="btn primary" disabled={!picked.length} onclick={confirm}>
        {picked.length === 1 ? `Add ${picked[0].label}` : picked.length ? `Add ${picked.length}` : "Add"}
      </button>
    </div>
    <div class="find">
      <input class="search" type="search" placeholder="Search apps" autocapitalize="off" autocomplete="off" bind:value={filter} onfocus={fresh} onpointerdown={fresh} oninput={() => (used = false)} />
      <RefreshButton busy={loading} label={onWindows ? "Refresh running apps" : "Refresh apps"} onclick={reload} />
      {#if onWindows}<PickProgramButton onpick={pickedFile} />{/if}
    </div>
    <div class="list">
      {#each shown as a (a.package)}
        {@const member = hasMember(a.package)}
        {@const owner = member ? undefined : taken[a.package]}
        {@const on = member || isPicked(a.package)}
        <button class="row pressdim" class:taken={!!owner} disabled={member || !!owner} aria-pressed={on}
          aria-label={member ? `${a.label}, added` : owner ? `${a.label}, in ${owner}` : a.label} onclick={() => toggle(a)}>
          <AppIcon pkg={a.package} label={a.label} size={36} />
          <span class="text">
            <span class="name">{a.label}</span>
            <span class="sub" class:plain={!!owner || !!a.note || member}>{member ? "Already added" : owner ? `In ${owner}` : a.note ?? a.package}</span>
          </span>
          <span class="state" class:on>
            {#if on}<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{/if}
          </span>
        </button>
      {:else}
        <p class="empty">{apps.length ? "No app matches." : "No apps to show."}</p>
      {/each}
    </div>
  </Sheet>
{:else if mode === "site" || mode === "allow"}
  {@const allowing = mode === "allow"}
  <Sheet {onclose} label="add-site-title">
    <h2 id="add-site-title">{allowing ? "Allow a site" : "Add a site"}</h2>
    <p class="body">{allowing ? "Keeps the site and all its subdomains open inside the sites this list blocks." : counting ? "Counts time on the site and all its subdomains in your browser." : "Blocks the site and all its subdomains in your browsers."}</p>
    <input class="mono" placeholder={allowing ? "music.example.com" : "example.com"} autocapitalize="off" autocomplete="off" bind:value={site} onkeydown={(e) => { if (e.key === "Enter") addSite(); }} />
    <button class="btn primary wide" disabled={!valid} onclick={addSite}>{refusal ?? `${allowing ? "Allow" : "Add"} ${valid ? domain : "site"}`}</button>
  </Sheet>
{/if}

<style>
  h2 { margin: 0; font-size: 22px; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  /* The heading keeps its one line; a long "Add <app>" shortens instead. */
  .head h2 { flex: 1 0 auto; white-space: nowrap; }
  .head .btn { flex: none; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .head .btn.primary { flex: 0 1 auto; min-width: 0; display: block; line-height: 42px; }
  .body { margin: 0; font-size: 14px; line-height: 1.45; color: var(--muted); }
  input { height: 44px; border-radius: 12px; border: 1px solid var(--line); background: var(--ground); color: var(--ink); padding: 0 14px; font: 500 15px var(--font); }
  input.mono { font-family: var(--mono); }
  .find { display: flex; gap: 8px; }
  .search { flex: 1; min-width: 0; height: 52px; font-size: 16px; }
  .search:focus { outline: none; border-color: var(--voucher); }
  /* One height however many apps match, so the sheet doesn't jump as you type. */
  .list { height: min(440px, 50vh); overflow-y: auto; overscroll-behavior: contain; display: flex; flex-direction: column; margin: 0 -4px; padding: 0 4px; }
  .row { flex: none; display: flex; align-items: center; gap: 12px; min-height: 58px; padding: 0; border: 0; border-top: 1px solid var(--divider); background: none; color: var(--ink); text-align: left; }
  .row:first-child { border-top: 0; }
  .row:disabled { cursor: default; opacity: .55; }
  .row.taken { opacity: .45; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name { font-size: 15px; font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { font: 500 11.5px var(--mono); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub.plain { font: 500 12px var(--font); }
  .state { width: 26px; height: 26px; flex: none; border-radius: 50%; border: 1px solid var(--line); display: grid; place-items: center; }
  .state.on { border-color: var(--voucher); background: var(--voucher); color: var(--voucher-ink); }
  .row:focus-visible { outline: 2px solid var(--voucher); outline-offset: 2px; border-radius: 8px; }
  .list .empty { margin: 8px 0; }
</style>
