<script lang="ts">
  // A new blocklist, built up here and sent to the Ledger on Save. A new
  // blocklist only adds blocking, so it applies at once. On a wide screen,
  // Apps, Sites, and the installed apps sit side by side. Opened from an app
  // in Distraction time's All apps (`?app=<package>&label=<name>`), it starts
  // with that app in it.
  import { actionFailed } from "$core/toast.svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { ledger, statusNow } from "$core/api";
  import Tag from "$core/components/Tag.svelte";
  import EntryList from "$lib/components/EntryList.svelte";
  import AddEntrySheets from "$lib/components/AddEntrySheets.svelte";
  import AppPicker from "$lib/components/AppPicker.svelte";
  import ColorButton from "$lib/components/ColorButton.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import { tabHref } from "$lib/components/RulesTabs.svelte";
  import ColorSheet from "$lib/components/ColorSheet.svelte";
  import SiteField from "$lib/components/SiteField.svelte";
  import { wide } from "$core/wide.svelte";
  import { onMount } from "svelte";
  import { LIST_COLORS, samePackage } from "$core/blocklists";
  import { hhmm } from "$lib/rules";
  import type { BlockedApp, BlockedSite, Status } from "$core/types";

  let name = $state("");
  /** An app to start with, from All apps: a package for each kind of device it's on. */
  let apps = $state<BlockedApp[]>(page.url.searchParams.getAll("app").map((p) => ({ package: p, label: page.url.searchParams.get("label") ?? p, note: null, on: true, added: true })));
  let sites = $state<BlockedSite[]>([]);
  let adding = $state<"app" | "site" | null>(null);
  let coloring = $state(false);
  /** The color, picked here or else the next unused one. */
  let color = $state(LIST_COLORS[0]);
  let picked = false;
  let morning = $state("06:00");
  function take(status: Status) {
    morning = hhmm(status.settings.morning_boundary);
    const used = new Set(Object.values(status.settings.blocklists).map((l) => l.color.toLowerCase()));
    if (!picked) color = LIST_COLORS.find((c) => !used.has(c.toLowerCase())) ?? LIST_COLORS[used.size % LIST_COLORS.length];
  }
  // Starts from the last status any screen fetched, so the color doesn't
  // change halfway through the slide up (see statusNow).
  { const cached = statusNow(); if (cached) take(cached); }
  onMount(async () => {
    try { take(await ledger<Status>("GET", "/status")); } catch {}
  });
  const addApps = (list: { package: string; label: string }[]) => {
    adding = null;
    apps = [...apps, ...list.filter((a) => !apps.some((x) => samePackage(x.package, a.package))).map((a) => ({ package: a.package, label: a.label, note: null, on: true, added: true }))];
  };
  const addApp = (a: { package: string; label: string }) => addApps([a]);
  const addSite = (s: string) => {
    adding = null;
    if (!sites.some((x) => x.site === s)) sites = [...sites, { site: s, note: null, on: true, added: true }];
  };

  // The id comes from the name; a name with no Latin letters or digits (游戏) gets a plain one.
  const id = $derived(name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "list");
  const valid = $derived(!!name.trim() && (apps.some((a) => a.on) || sites.some((s) => s.on)));

  async function save() {
    try {
      const status = await ledger<Status>("GET", "/status");
      const taken = new Set(Object.keys(status.settings.blocklists));
      let key = id, n = 2;
      while (taken.has(key)) key = `${id}-${n++}`;
      await ledger("POST", "/change", { NewBlocklist: { id: key, list: { name: name.trim(), color, premade: false, on: true, apps, sites } } });
      goto(tabHref("distractions"));
    } catch (e) { actionFailed(e, "The Ledger turned this blocklist down."); }
  }
</script>

<main class:split={wide.on}>
  <PageHeader title="New blocklist" back={tabHref("distractions")} backLabel="Back to Distractions">
    <Tag premade={false} />
  </PageHeader>

  <div class="panes">
    <div class="pane">
      <label class="field">
        <span class="cap">Name</span>
        <!-- svelte-ignore a11y_autofocus -->
        <span class="namerow">
          <input placeholder="For example: Games" bind:value={name} autofocus />
          <ColorButton {color} round label={name || "New blocklist"} onclick={() => (coloring = true)} />
        </span>
      </label>

      <EntryList title="Apps" icons empty={wide.on ? "Tap apps on the right to block them" : "No apps yet"} onadd={wide.on ? undefined : () => (adding = "app")}
        rows={apps.map((a) => ({ key: a.package, name: a.label, note: a.note, on: a.on, added: true }))}
        ontoggle={(key, on) => (apps = apps.map((a) => (a.package === key ? { ...a, on } : a)))}
        onremove={(key) => (apps = apps.filter((a) => a.package !== key))} />

      {#if !wide.on}{@render siteList()}{/if}

      <div class="footnote">Blocks from Save. Removing entries later waits for {morning}.</div>
      <button class="btn primary wide save" disabled={!valid} onclick={save}>Save blocklist</button>
    </div>
    {#if wide.on}
      <div class="pane">
        <SiteField onadd={addSite} />
        {@render siteList()}
      </div>
      <AppPicker members={apps.map((a) => a.package)} games onadd={addApp} />
    {/if}
  </div>
</main>

{#snippet siteList()}
  <EntryList title="Sites" empty="No sites yet" onadd={wide.on ? undefined : () => (adding = "site")}
    rows={sites.map((s) => ({ key: s.site, name: s.site, note: s.note, on: s.on, added: true }))}
    ontoggle={(key, on) => (sites = sites.map((s) => (s.site === key ? { ...s, on } : s)))}
    onremove={(key) => (sites = sites.filter((s) => s.site !== key))} />
{/snippet}

<AddEntrySheets mode={adding} members={apps.map((a) => a.package)} onclose={() => (adding = null)} onapps={addApps} onsite={addSite} />

{#if coloring}
  <ColorSheet title="{name || "New blocklist"} color" current={color} onpick={(c) => { coloring = false; if (c) { color = c; picked = true; } }} onclose={() => (coloring = false)} />
{/if}

<style>
  main { min-height: 100%; padding: 0 20px 12px; display: flex; flex-direction: column; gap: 10px; }
  .namerow { display: flex; gap: 10px; }
  .namerow input { flex: 1; min-width: 0; }
  .panes, .pane { flex: 1; display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  /* Wide: Apps, Sites, and the installed apps, each scrolling on its own. */
  main.split { height: 100%; min-height: 0; padding: 0 32px 24px; gap: 16px; }
  main.split .panes { min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, .8fr); gap: 24px; }
  main.split .pane { min-height: 0; overflow-y: auto; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  input { height: 44px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); padding: 0 14px; font: 700 15px var(--font); }
  input:focus { outline: none; border-color: var(--voucher); }
  .footnote { font-size: 12px; color: var(--muted); line-height: 1.4; }
  .save { margin-top: auto; }
</style>
