<script lang="ts">
  // Edit one blocklist. Every switch, add, or remove is sent to the Ledger at
  // once: adding blocks now; switching off or removing waits for 06:00.
  // Allowed sites, kept open inside the list's sites, go the other way:
  // allowing waits, taking one away is immediate. On a wide screen, Apps,
  // Sites, and the installed apps sit side by side. Reset on a premade
  // list first lists what it would change and when, against the list as
  // the Ledger ships it.
  import { shownByNotice } from "$core/health.svelte";
  import { actionFailed } from "$core/toast.svelte";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { ledger, premadeList, premadeNow, statusNow } from "$core/api";
  import Tag from "$core/components/Tag.svelte";
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import { LEDGER_NOTICE } from "$lib/notices";
  import { untilFresh } from "$lib/untilFresh";
  import EntryList from "$lib/components/EntryList.svelte";
  import AddEntrySheets from "$lib/components/AddEntrySheets.svelte";
  import AppPicker from "$lib/components/AppPicker.svelte";
  import ColorButton from "$lib/components/ColorButton.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import { tabHref } from "$lib/components/RulesTabs.svelte";
  import ColorSheet from "$lib/components/ColorSheet.svelte";
  import SiteField from "$lib/components/SiteField.svelte";
  import { wide } from "$core/wide.svelte";
  import { onSite, resetChanges, siteName } from "$core/blocklists";
  import { hhmm } from "$lib/rules";
  import type { BlockedSite, Blocklist, Status } from "$core/types";

  const id = page.url.searchParams.get("id") ?? "";
  // Starts from the last status any screen fetched, so the editor slides up
  // fully drawn instead of empty until its own answer comes (see statusNow).
  // It takes no taps until that answer, so nothing is changed from an old copy.
  let status = $state.raw<Status | null>(statusNow());
  let fresh = $state(false);
  let name = $state(statusNow()?.settings.blocklists[id]?.name ?? "");
  let adding = $state<"app" | "site" | "allow" | null>(null);
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let coloring = $state(false);
  let confirming = $state(false);
  /** The list as shipped, for Reset; null until loaded, or from an older Ledger. */
  let shipped = $state.raw<Blocklist | null>(premadeNow(id));
  /** Asked for it since this editor opened: once is enough, as it only changes with the Ledger's version. */
  let askedShipped = false;
  async function loadShipped() {
    if (askedShipped || !list?.premade) return;
    askedShipped = true;
    // Null when it can't be fetched, so an old copy never says what Reset does.
    shipped = await premadeList(id);
    if (!shipped) askedShipped = false;
  }

  const list = $derived(status?.settings.blocklists[id] ?? null);
  const morning = $derived(status ? hhmm(status.settings.morning_boundary) : "06:00");
  const blockedSites = $derived(list?.sites.filter((s) => !s.allowed) ?? []);
  /** Allowed sites waiting for the morning to be added: not in the list yet. */
  const allowing = $derived<BlockedSite[]>((status?.pending ?? []).flatMap(([c]) => {
    const ch = (c as any).BlockSite;
    return ch?.list === id && ch.site.allowed && ch.site.on && !list?.sites.some((s) => s.site === ch.site.site) ? [ch.site as BlockedSite] : [];
  }));
  /** What Reset would change, or null when it can't be told. */
  const changes = $derived(list && shipped ? resetChanges(list, shipped) : null);
  const opens = $derived(changes?.some((c) => c.opens) ?? false);
  /** A Reset already sent and waiting for the morning. */
  const resetWaiting = $derived((status?.pending ?? []).some(([c]) => (c as any).ResetBlocklist === id));
  const allowedSites = $derived([...(list?.sites.filter((s) => s.allowed) ?? []), ...allowing]);
  /** Every site in the list, so none is added twice. */
  const taken = $derived(Object.fromEntries([...(list?.sites ?? []), ...allowing].map((s) => [`site:${s.site}`, list?.name ?? ""])));
  /** An Allowed site must sit inside one of the sites this list blocks. */
  const outside = (domain: string) =>
    blockedSites.some((s) => s.site !== domain && !s.site.startsWith("list:") && onSite(domain, s.site)) ? null : "Not inside a blocked site";

  /** A pending change that will switch off or remove this entry. */
  function waiting(kind: "app" | "site", key: string): string | null {
    for (const [c] of status?.pending ?? []) {
      const ch = c as any;
      if (kind === "app" && ch.BlockApp?.list === id && ch.BlockApp.app.package === key && !ch.BlockApp.app.on) return `Off at ${morning}`;
      if (kind === "app" && ch.RemoveApp?.list === id && ch.RemoveApp.package === key) return `Removed at ${morning}`;
      if (kind === "site" && ch.BlockSite?.list === id && ch.BlockSite.site.site === key && ch.BlockSite.site.allowed && ch.BlockSite.site.on) return `Allowed at ${morning}`;
      if (kind === "site" && ch.BlockSite?.list === id && ch.BlockSite.site.site === key && !ch.BlockSite.site.on) return `Off at ${morning}`;
      if (kind === "site" && ch.RemoveSite?.list === id && ch.RemoveSite.site === key) return `Removed at ${morning}`;
    }
    return null;
  }

  /** Grows each time this editor is seen again; an answer asked for before that is old. */
  let seen = 0;
  async function load() {
    const asked = seen;
    // Beside the status, not after it, when the saved copy already says it's premade.
    loadShipped();
    try {
      const s = await ledger<Status>("GET", "/status");
      if (asked !== seen) return;
      status = s;
      name = status.settings.blocklists[id]?.name ?? "";
      fresh = true;
      error = null;
      loadShipped();
    } catch (e) { error = String(e); }
  }
  /** Sends one change; its effect, or null if the Ledger turned it down. */
  async function send(change: Record<string, unknown>): Promise<"Now" | { At: string } | null> {
    try {
      const effect = await ledger<"Now" | { At: string }>("POST", "/change", change);
      note = effect === "Now" ? "Applied now." : `Waits for ${morning}.`;
      await load();
      return effect;
    } catch (e) { actionFailed(e, "The Ledger turned this change down."); return null; }
  }
  /** Deleting a list that unblocks nothing applies now, and there's nothing left here to show. */
  async function remove() {
    const effect = await send({ DeleteBlocklist: id });
    confirming = false;
    if (effect === "Now") goto(tabHref("distractions"));
  }
  async function reset() {
    await send({ ResetBlocklist: id });
    confirming = false;
  }
  function rename() {
    if (list && name.trim() && name.trim() !== list.name) send({ RenameBlocklist: { id, name: name.trim() } });
  }

  const addApp = (a: { package: string; label: string }) => addApps([a]);
  /** One change per app, in turn, so each reads the list the last one left. */
  async function addApps(apps: { package: string; label: string }[]) {
    adding = null;
    for (const a of apps) await send({ BlockApp: { list: id, app: { package: a.package, label: a.label, note: null, on: true, added: true } } });
  }
  const addSite = (site: string) => {
    adding = null;
    send({ BlockSite: { list: id, site: { site, note: null, on: true, added: true, allowed: false } } });
  };
  const allowSite = (site: string) => {
    adding = null;
    send({ BlockSite: { list: id, site: { site, note: null, on: true, added: true, allowed: true } } });
  };
  /** Switching an Allowed site that is still waiting off just cancels it. */
  function toggleAllowed(key: string, on: boolean) {
    const s = allowedSites.find((x) => x.site === key)!;
    if (!on && !list?.sites.some((x) => x.site === key)) send({ RemoveSite: { list: id, site: key } });
    else send({ BlockSite: { list: id, site: { ...s, on } } });
  }

  onMount(() => untilFresh(load, () => fresh, () => { seen++; fresh = false; }));
</script>

<main class:split={wide.on}>
  <PageHeader title="Edit blocklist" back={tabHref("distractions")} backLabel="Back to Distractions">
    {#if list}<Tag premade={list.premade} />{/if}
  </PageHeader>
  {#if error && !shownByNotice(error)}<p class="error">{error}</p>{/if}
  <LedgerNotice {...LEDGER_NOTICE} />

  {#if list}
    <div class="panes" inert={!fresh}>
      <div class="pane">
        <label class="field">
          <span class="cap">Name</span>
          <span class="namerow">
            <input bind:value={name} onblur={rename} onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()} />
            <ColorButton color={list.color} round label={list.name} onclick={() => (coloring = true)} />
          </span>
        </label>

        <EntryList title="Apps" icons empty={wide.on ? "Tap apps on the right to block them" : "No apps yet"} onadd={wide.on ? undefined : () => (adding = "app")}
          rows={list.apps.map((a) => ({ key: a.package, name: a.label, note: a.note, on: a.on, added: a.added, waiting: waiting("app", a.package) }))}
          ontoggle={(key, on) => { const a = list.apps.find((x) => x.package === key)!; send({ BlockApp: { list: id, app: { ...a, on } } }); }}
          onremove={(key) => send({ RemoveApp: { list: id, package: key } })} />

        {#if !wide.on}{@render sites()}{/if}

        <div class="footnote">Adding: now. Switching off or removing: at {morning}.{#if blockedSites.length}{` Allowing a site: at ${morning}. Taking one away: now.`}{/if}</div>
        <!-- A waiting Reset says when in its own box below. -->
        {#if note && !resetWaiting}<div class="footnote">{note}</div>{/if}

        <div class="actions">
          {#if list.premade && resetWaiting}
            {@render resetList(`Resets at ${morning}`)}
          {:else if list.premade && confirming}
            {#if changes}{@render resetList("Reset")}{/if}
            <button class="btn wide" disabled={changes?.length === 0} onclick={reset}>Reset {list.name}</button>
            <button class="btn wide ghost" onclick={() => (confirming = false)}>Keep it as it is</button>
            <div class="footnote">{changes?.length === 0 ? "Nothing to change." : !changes ? `If this unblocks anything, it waits for ${morning}.` : opens ? `Waits for ${morning}, because it opens something.` : "Applies now: it only blocks more."}</div>
          {:else if list.premade}
            <button class="btn wide" onclick={() => (confirming = true)}>Reset to the premade list</button>
          {:else if confirming}
            <button class="btn wide danger" onclick={remove}>Delete {list.name}</button>
            <div class="footnote">If this unblocks anything, deleting waits for {morning}. Otherwise it applies now.</div>
          {:else}
            <button class="btn wide danger" onclick={() => (confirming = true)}>Delete blocklist</button>
          {/if}
        </div>
      </div>
      {#if wide.on}
        <div class="pane">
          <SiteField onadd={addSite} {taken} />
          {@render sites()}
        </div>
        <AppPicker members={list.apps.map((a) => a.package)} games onadd={addApp} />
      {/if}
    </div>
  {/if}
</main>

{#snippet resetList(title: string)}
  {#if changes?.length}
    <div class="reset">
      <span class="cap">{title}</span>
      <div class="changes">
        {#each changes as c (c.does + c.name)}
          <span class="does" class:opens={c.opens}>{c.does}</span><span class="what">{c.name}</span>
        {/each}
      </div>
    </div>
  {:else if changes}
    <div class="footnote">Already the premade list.</div>
  {/if}
{/snippet}

{#snippet sites()}
  {#if list}
    <EntryList title="Sites" empty="No sites yet" onadd={wide.on ? undefined : () => (adding = "site")}
      rows={blockedSites.map((s) => ({ key: s.site, name: siteName(s.site), note: s.note, on: s.on, added: s.added, waiting: waiting("site", s.site) }))}
      ontoggle={(key, on) => { const s = list.sites.find((x) => x.site === key)!; send({ BlockSite: { list: id, site: { ...s, on } } }); }}
      onremove={(key) => send({ RemoveSite: { list: id, site: key } })} />
    <!-- Only a list that blocks sites can keep one open inside them. -->
    {#if blockedSites.length || allowedSites.length}
      {#if wide.on}<SiteField label="Allow sites" placeholder="music.example.com" verb="Allow" onadd={allowSite} {taken} refuse={outside} />{/if}
      <EntryList title="Allowed sites" empty="None: everything on these sites is blocked" onadd={wide.on ? undefined : () => (adding = "allow")}
        rows={allowedSites.map((s) => ({ key: s.site, name: s.site, note: s.note ?? "Open while the rest is blocked", on: s.on, added: s.added, waiting: waiting("site", s.site) }))}
        ontoggle={toggleAllowed}
        onremove={(key) => send({ RemoveSite: { list: id, site: key } })} />
    {/if}
  {/if}
{/snippet}

<AddEntrySheets mode={adding} members={list?.apps.map((a) => a.package) ?? []} {taken} refuse={adding === "allow" ? outside : undefined}
  onclose={() => (adding = null)} onapps={addApps} onsite={(site) => (adding === "allow" ? allowSite : addSite)(site)} />

{#if coloring && list}
  <ColorSheet title="{list.name} color" current={list.color} onpick={(c) => { coloring = false; if (c) send({ BlocklistColor: { id, color: c } }); }} onclose={() => (coloring = false)} />
{/if}

<style>
  main { min-height: 100%; padding: 0 20px 12px; display: flex; flex-direction: column; gap: 10px; }
  .namerow { display: flex; gap: 10px; }
  .namerow input { flex: 1; min-width: 0; }
  .panes, .pane { flex: 1; display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .actions { margin-top: auto; display: flex; flex-direction: column; gap: 8px; }
  /* Wide: Apps, Sites, and the installed apps, each scrolling on its own. */
  main.split { height: 100%; min-height: 0; padding: 0 32px 24px; gap: 16px; }
  main.split .panes { min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, .8fr); gap: 24px; }
  main.split .pane { min-height: 0; overflow-y: auto; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  input { height: 44px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); padding: 0 14px; font: 700 15px var(--font); }
  input:focus { outline: none; border-color: var(--voucher); }
  .footnote { font-size: 12px; color: var(--muted); line-height: 1.4; }
  .error { margin: 0; color: var(--danger-text); }
  .reset { display: flex; flex-direction: column; gap: 8px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 14px; background: var(--surface); }
  .changes { display: grid; grid-template-columns: max-content minmax(0, 1fr); align-items: baseline; gap: 6px 12px; }
  .does { font: 600 11px/1.3 var(--mono); letter-spacing: .06em; text-transform: uppercase; color: var(--muted); }
  .does.opens { color: var(--danger-text); }
  .what { font: 600 14px/1.3 var(--font); color: var(--ink); overflow-wrap: anywhere; }
</style>
