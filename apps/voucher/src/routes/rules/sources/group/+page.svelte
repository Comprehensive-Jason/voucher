<script lang="ts">
  // One source group: its name, color, and what it counts (apps, and sites
  // as `site:<domain>` members), and for Workout its heart rate. With no
  // `id` it makes a new group, sent to the Ledger on Save. On a wide screen, as in the blocklist editor, the
  // group, its Sites, and the installed apps sit side by side, so adding one
  // is a single tap. Taking an app or site out, renaming, or deleting applies
  // now; a new group, or a new app or site in one, waits for 06:00. A running
  // group's rate bar is applied only once confirmed; a new one's goes with Save.
  // A new group still waiting for 06:00 opens as a draft: Save sends it
  // again under the same id, which replaces the waiting one (it still starts
  // at 06:00), and Delete cancels it.
  import { shownByNotice } from "$core/health.svelte";
  import { actionFailed, flash } from "$core/toast.svelte";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { ledger, statusNow } from "$core/api";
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
  import ApplyRow from "$lib/components/ApplyRow.svelte";
  import RuleSlider from "$lib/components/RuleSlider.svelte";
  import WorkoutHeartRate from "$lib/components/WorkoutHeartRate.svelte";
  import SiteField from "$lib/components/SiteField.svelte";
  import PlansCalendarSheet from "$lib/components/PlansCalendarSheet.svelte";
  import { locationGranted, onWindows, requestLocationAccess } from "$lib/device";
  import { RATE_RANGE, SPARE, defaultColorOf, isSite, memberName, rateText, styleOf } from "$core/sources";
  import { wide } from "$core/wide.svelte";
  import { platformOf } from "$core/blocklists";
  import { applyLabel, hhmm, until } from "$lib/rules";
  import type { Source, Status } from "$core/types";

  const id = page.url.searchParams.get("id");
  let status = $state.raw<Status | null>(null);
  let name = $state("");
  let adding = $state<"app" | "site" | null>(null);
  let confirming = $state(false);
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let coloring = $state(false);
  /** A new group's rate, and the rate a knob is snapped to while dragging. */
  let draftEvery = $state(30);
  let ratePreview = $state<number | null>(null);
  /** The rate a running group's knob was let go on, shown greyed until it's applied or dropped. */
  let rateChosen = $state<number | null>(null);
  /** A new group's color, once picked here. */
  let draftColor = $state<string | null>(null);
  /** A new group's apps and sites (`site:<domain>`), before Save. */
  let draft = $state<{ package: string; label: string }[]>([]);

  const group = $derived<Source | null>(id ? status?.settings.sources[id] ?? null : null);
  /** This id's new group, if it's still waiting for the morning, and where it waits. */
  const waitingNew = $derived.by(() => {
    if (!id || group) return null;
    const index = (status?.pending ?? []).findIndex(([c]) => (c as any).AddSource?.id === id);
    if (index < 0) return null;
    const [change, at] = status!.pending[index];
    return { index, change, source: (change as any).AddSource.source as Source, at };
  });
  /** Edited here and sent on Save: a new group, or one still waiting to start. */
  const drafting = $derived(!id || !!waitingNew);
  const morning = $derived(status ? hhmm(status.settings.morning_boundary) : "06:00");
  /** The members this group will have once its waiting changes apply. */
  const queued = $derived.by(() => {
    const hit = [...(status?.pending ?? [])].reverse().find(([c]) => (c as any).SourceApps?.id === id);
    return hit ? { packages: (hit[0] as any).SourceApps.packages as string[], labels: (hit[0] as any).SourceApps.labels ?? {}, at: hit[1] } : null;
  });
  const members = $derived(group ? [...new Set([...group.packages, ...(queued?.packages ?? [])])] : []);
  const labelOf = (p: string) => group?.labels?.[p] ?? queued?.labels[p] ?? draft.find((a) => a.package === p)?.label ?? memberName(p);
  /** What the group counts, or will once Saved: apps and sites, listed apart. */
  const listed = $derived(group ? members : draft.map((a) => a.package));
  const appMembers = $derived(listed.filter((p) => !isSite(p)));
  const siteMembers = $derived(listed.filter(isSite));
  /** Apps and sites other groups count, or have asked for from the morning,
   *  which can't join this one: the Ledger gives each to whoever asked first. */
  const taken = $derived.by(() => {
    const out: Record<string, string> = {};
    for (const [other, s] of Object.entries(status?.settings.sources ?? {})) {
      if (other !== id) for (const p of s.packages) out[p] = s.name || styleOf(other).name;
    }
    // Only waiting changes that will apply, as the Ledger counts them: a new
    // group whose id is already running, or apps for a deleted group, never do.
    const running = status?.settings.sources ?? {};
    for (const [c] of status?.pending ?? []) {
      const added = (c as any).AddSource as { id: string; source: Source } | undefined;
      const apps = (c as any).SourceApps as { id: string; packages: string[] } | undefined;
      if (added && added.id !== id && !running[added.id]) for (const p of added.source.packages) out[p] ??= added.source.name || added.id;
      if (apps && apps.id !== id && running[apps.id]) for (const p of apps.packages) out[p] ??= running[apps.id].name || styleOf(apps.id).name;
    }
    return out;
  });

  /** The Ledger has answered since this editor opened. Until then it shows
   *  the last status any screen fetched (statusNow), so it slides up fully
   *  drawn, but an existing or waiting group takes no taps: a change made
   *  from that copy could undo one made since, as Save and the member list
   *  send whole lists. A new group stays live, so its name field keeps focus. */
  let fresh = $state(false);
  /** Shows an answer from the Ledger. */
  function take(s: Status) {
    status = s;
    if (id && s.settings.sources[id]) name = s.settings.sources[id].name;
    // A waiting new group fills the draft from each copy until the Ledger's
    // own answer; later loads leave edits alone.
    if (!fresh && waitingNew) {
      const w = waitingNew.source;
      name = w.name;
      draftEvery = w.every;
      draftColor = w.color ?? null;
      draft = w.packages.map((p) => ({ package: p, label: w.labels?.[p] ?? memberName(p) }));
    }
  }
  { const cached = statusNow(); if (cached) take(cached); }
  /** Grows each time this editor is seen again; an answer asked for before that is old. */
  let seen = 0;
  async function load() {
    const asked = seen;
    try {
      const s = await ledger<Status>("GET", "/status");
      if (asked !== seen) return;
      take(s);
      fresh = true;
      error = null;
    } catch (e) { error = String(e); }
  }
  /** Has the Ledger's own answer, for what's sent as a whole: a sheet stays
   *  usable while the editor under it waits for one. */
  async function caughtUp(): Promise<boolean> {
    if (!fresh) await load();
    if (!fresh) actionFailed(error, "Couldn't save: the Ledger didn't answer.");
    return fresh;
  }
  /** Sends one change; true if the Ledger took it. */
  async function send(change: Record<string, unknown>): Promise<boolean> {
    try {
      const effect = await ledger<"Now" | { At: string }>("POST", "/change", change);
      note = effect === "Now" ? "Applied now." : `Waits for ${morning}.`;
      await load();
      return true;
    } catch (e) { actionFailed(e, "The Ledger turned this change down."); return false; }
  }
  function rename() {
    if (id && group && name.trim() && name.trim() !== group.name) send({ RenameSource: { id, name: name.trim() } });
  }
  /** Sends the whole member list, with names for each. */
  function setMembers(packages: string[], extra: Record<string, string> = {}): Promise<boolean> {
    const labels = Object.fromEntries(packages.map((p) => [p, extra[p] ?? labelOf(p)]));
    return send({ SourceApps: { id, packages, labels } });
  }

  /** The first spare color no source is drawn in yet, for a new group. */
  const spare = $derived.by(() => {
    const used = new Set(Object.keys(status?.settings.sources ?? {}).map((s) => styleOf(s).color.toLowerCase()));
    return SPARE.find((c) => !used.has(c.toLowerCase())) ?? SPARE[0];
  });
  // A waiting group with no color of its own is drawn in its default, as on the Sources card.
  const color = $derived(group ? styleOf(id!).color : draftColor ?? (waitingNew ? defaultColorOf(id!) : spare));
  function pickColor(c: string | null) {
    coloring = false;
    if (group) send({ SourceColor: { id, color: c } });
    else draftColor = c;
  }
  const kind = $derived(group?.kind ?? "focus");
  const every = $derived(group?.every ?? draftEvery);
  /** A faster rate waiting for the morning. */
  const waitingRate = $derived.by(() => {
    const hit = [...(status?.pending ?? [])].reverse().find(([c]) => (c as any).Source?.id === id);
    return hit && (hit[0] as any).Source.on ? { every: (hit[0] as any).Source.every as number, at: hit[1] } : null;
  });
  function chooseRate(v: number | null) {
    if (group) rateChosen = v;
    else if (v !== null) draftEvery = v;
  }
  /** Whether the group is asked to be on: a switch-on still waiting stays asked for, so a new rate goes with it. */
  const askedOn = $derived.by(() => {
    const waiting = [...(status?.pending ?? [])].reverse().find(([c]) => (c as any).Source?.id === id);
    return waiting ? !!(waiting[0] as any).Source.on : !!group?.on;
  });
  /** Sends the confirmed rate. The choice stays put if the Ledger didn't
   *  take it, as does a bar moved again meanwhile. */
  async function applyRate() {
    const v = rateChosen;
    if (v === null) return;
    if (await send({ Source: { id, on: askedOn, every: v } }) && rateChosen === v) rateChosen = null;
  }
  // A choice that wouldn't change anything any more is dropped.
  $effect(() => { if (rateChosen === (waitingRate?.every ?? every)) rateChosen = null; });

  /** Sites and the app picker sit beside the group on a wide screen; sources that aren't apps have neither. */
  const split = $derived(wide.on && (drafting || group?.kind === "focus"));
  async function addApps(list: { package: string; label: string }[]) {
    adding = null;
    if (!group) { draft = [...draft, ...list.filter((a) => !draft.some((x) => x.package === a.package))]; return; }
    if (!(await caughtUp()) || !group) return;
    const fresh = list.filter((a) => !members.includes(a.package));
    if (fresh.length) setMembers([...members, ...fresh.map((a) => a.package)], Object.fromEntries(fresh.map((a) => [a.package, a.label])));
  }
  const addApp = (a: { package: string; label: string }) => addApps([a]);
  /** A site joins as `site:<domain>`, named by its domain. */
  const addSite = (domain: string) => addApp({ package: `site:${domain}`, label: domain });
  /** A list's rows: a draft's, or a saved group's with what waits for the morning. */
  const rowsOf = (list: string[]) => list.map((p) => ({ key: p, name: labelOf(p), on: true, added: true,
    // The list adds "Windows" or "Mobile"; an Android app also shows its package.
    note: isSite(p) || platformOf(p) === "Windows" ? null : p,
    waiting: !group || group.packages.includes(p) ? null : `Counts from ${morning}, ${until(queued!.at)}` }));
  async function remove(key: string) {
    if (!group) { draft = draft.filter((a) => a.package !== key); return; }
    // With an app still waiting to join, the Ledger takes this one out now
    // and keeps the waiting ones waiting, in one request.
    await setMembers(members.filter((p) => p !== key));
  }

  // A new group's id comes from its name; a clash, with a group or with one
  // still waiting to start, gets a number. A name with no Latin letters or
  // digits (中文) gets a plain one.
  const newId = $derived(name.trim() ? name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "source" : "");
  /** Save is on its way: a second tap could pick a second id for the same group. */
  let saving = $state(false);
  async function save() {
    if (saving) return;
    saving = true;
    try { await sendDraft(); } finally { saving = false; }
  }
  async function sendDraft() {
    // A new group's id is picked against what the Ledger has now: this page
    // may have been open, or out of sight, since before another was added.
    if (!id) fresh = false;
    if (!(await caughtUp())) return;
    if (!status || !newId || !draft.length) return;
    // Sent after it started (06:00 passed) or after it was deleted elsewhere,
    // the Ledger would take it as another new source: one ignored, or one
    // brought back. So look again first; the page then shows what's there.
    if (waitingNew) {
      try {
        const now = await ledger<Status>("GET", "/status");
        const waiting = now.pending.find(([c]) => (c as any).AddSource?.id === id);
        if (waiting && JSON.stringify(waiting[0]) !== JSON.stringify(waitingNew.change)) {
          status = now;
          flash("It was changed on another device. Save again to replace that with this.");
          return;
        }
        if (!waiting) {
          status = now;
          flash(now.settings.sources[id!] ? `${now.settings.sources[id!].name} has started, so these changes weren't saved. Edit it here.`
            : "It was deleted, so these changes weren't saved.");
          if (!now.settings.sources[id!]) back();
          return;
        }
      } catch (e) { actionFailed(e, "Couldn't save: the Ledger didn't answer."); return; }
    }
    const ids = new Set([...Object.keys(status.settings.sources),
      ...status.pending.flatMap(([c]) => (c as any).AddSource ? [(c as any).AddSource.id as string] : [])]);
    // A waiting group keeps its id, so the Ledger replaces it rather than adding a second.
    let key = waitingNew ? id! : newId, n = 2;
    if (!waitingNew) while (ids.has(key)) key = `${newId}-${n++}`;
    // A waiting group keeps no color of its own (null) unless one was picked.
    const source: Source = { ...waitingNew?.source, name: name.trim(), kind: "focus", on: true, every: draftEvery, color: waitingNew ? draftColor ?? undefined : color,
      packages: draft.map((a) => a.package), labels: Object.fromEntries(draft.map((a) => [a.package, a.label])) };
    try {
      await ledger("POST", "/change", { AddSource: { id: key, source } });
      goto(tabHref("sources"));
    } catch (e) { actionFailed(e, "The Ledger turned this source down."); }
  }
  /** Drops a new group that hasn't started; only that waiting change, or none if the queue moved. */
  async function cancelWaiting() {
    if (!waitingNew) return;
    try {
      await ledger("POST", `/cancel?index=${waitingNew.index}`, waitingNew.change);
      back();
    } catch (e) { confirming = false; actionFailed(e, "Couldn't delete it: the Ledger said no."); load(); }
  }

  // Plans: its calendars, and precise location on the phone that checks in.
  let pickingCalendar = $state(false);
  let located = $state<boolean | null>(null);
  /** Each `cal:<account>|<name>` member as a row: its name, under its account. */
  const calendarRows = $derived(members.map((m) => ({ key: m, name: labelOf(m), on: true, added: true,
    note: m.slice(4).split("|")[0] ?? null,
    waiting: group?.packages.includes(m) ? null : `Counts from ${morning}, ${until(queued!.at)}` })));
  /** Saves the sheet's calendars in one request: the Ledger takes the ones
   *  taken out away now, and the new ones wait for the morning. */
  async function saveCalendars(next: string[], names: Record<string, string>) {
    const before = members;
    if (!(await caughtUp())) return;
    // Only what was changed here: what another device added meanwhile stays, and what it took out stays out.
    const kept = members.filter((m) => next.includes(m) || !before.includes(m));
    if (await setMembers([...kept, ...next.filter((m) => !before.includes(m) && !kept.includes(m))], names)) pickingCalendar = false;
  }
  const back = () => goto(tabHref("sources"));
  // A draft is kept as it was left: it holds edits not sent yet, and Save looks again first.
  onMount(() => untilFresh(load, () => fresh, () => { if (!drafting) { seen++; fresh = false; } }));
  onMount(() => {
    if (onWindows) return;
    // Android answers the location request in its own dialog: look again when the app is back.
    const look = () => locationGranted().then((g) => (located = g));
    look();
    const again = () => { if (document.visibilityState === "visible" && located === false) look(); };
    document.addEventListener("visibilitychange", again);
    const poll = setInterval(again, 2000);
    return () => { document.removeEventListener("visibilitychange", again); clearInterval(poll); };
  });
</script>

<main class:split class:solo={wide.on && !split}>
  <PageHeader title={id ? "Edit source" : "New source"} back={back} backLabel="Back to Sources" />
  {#if error && !shownByNotice(error)}<p class="error">{error}</p>{/if}
  <LedgerNotice {...LEDGER_NOTICE} />

  {#if !id || group || waitingNew}
    <div class="panes" inert={!fresh && !!id}>
      <div class="pane">
        <label class="field">
          <span class="cap">Name</span>
          <span class="namerow">
            {#if !id}
              <!-- svelte-ignore a11y_autofocus -->
              <input placeholder="For example: Chinese" bind:value={name} autofocus />
            {:else if waitingNew}
              <input bind:value={name} />
            {:else}
              <input bind:value={name} onblur={rename} onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()} />
            {/if}
            <ColorButton {color} label={name || "New source"} onclick={() => (coloring = true)} />
          </span>
        </label>

        <div class="ratecard">
          <span class="cap">To earn a Voucher</span>
          <div class="rate">
            <div class="mono rtext" class:preview={(ratePreview ?? rateChosen ?? every) !== every}>{rateText(kind, ratePreview ?? rateChosen ?? every)}</div>
            <RuleSlider small strict="right" label="To earn a Voucher" {...RATE_RANGE[kind]} value={every} onpreview={(v) => (ratePreview = v)}
              pending={waitingRate?.every ?? null} chosen={rateChosen} onchoose={chooseRate} />
          </div>
          {#if rateChosen !== null && group && status}
            <ApplyRow label={applyLabel(askedOn && (!group.on || rateChosen < group.every), status)} onapply={applyRate} oncancel={() => (rateChosen = null)} />
          {/if}
          {#if waitingRate}<div class="waiting">{rateText(kind, waitingRate.every)} at {morning}, {until(waitingRate.at)}</div>{/if}
          {#if group?.kind === "workout" && status}<WorkoutHeartRate {status} onchange={(bpm) => send({ WorkoutHeartRate: bpm })} />{/if}
        </div>

        {#if drafting}
          <EntryList title="Apps" icons empty={split ? "Tap apps on the right to add them" : "No apps yet"} switches={false}
            onadd={split ? undefined : () => (adding = "app")} rows={rowsOf(appMembers)} onremove={remove} />
          {#if !split}{@render sites()}{/if}
          {#if waitingNew}
            <div class="footnote">Not counting yet. It starts at {morning}, {until(waitingNew.at)}, with what you save here.</div>
            <div class="actions">
              <button class="btn primary wide" disabled={saving || !newId || !draft.length} onclick={save}>Save changes</button>
              {#if confirming}
                <button class="btn wide danger" onclick={cancelWaiting}>Delete {waitingNew.source.name} now</button>
                <div class="footnote">It never starts. Adding it back later waits for {morning}.</div>
              {:else}
                <button class="btn wide danger" onclick={() => (confirming = true)}>Delete source</button>
              {/if}
            </div>
          {:else}
            <div class="footnote">Time in these apps and sites adds up. A new source counts from {morning}.</div>
            <button class="btn primary wide save" disabled={saving || !newId || !draft.length} onclick={save}>Save source</button>
          {/if}
        {:else if group}
          {#if group.kind === "focus"}
            <EntryList title="Apps" icons empty={siteMembers.length ? "No apps" : "No apps or sites: this source counts nothing"} switches={false}
              onadd={split ? undefined : () => (adding = "app")} rows={rowsOf(appMembers)} onremove={remove} />
            {#if !split}{@render sites()}{/if}
            <div class="footnote">Taking an app or site out: now. Adding one: at {morning}.</div>
          {:else if group.kind === "tasks"}
            <EntryList title="Services" empty="No services"
              rows={["todoist", "clickup"].map((p) => ({ key: p, name: p === "todoist" ? "Todoist" : "ClickUp",
                note: p === "todoist" ? "Counts planned duration" : "Counts tracked time, or else the estimate", on: members.includes(p), added: false,
                waiting: !group.packages.includes(p) && members.includes(p) ? `Counts from ${morning}` : null }))}
              ontoggle={(key, on) => on ? setMembers([...members, key], { todoist: "Todoist", clickup: "ClickUp" }) : remove(key)} />
            <div class="footnote">Switching a service off: now. On: at {morning}.</div>
          {:else if group.kind === "plans"}
            <EntryList title="Calendars" empty="No calendars yet" switches={false} onadd={() => (pickingCalendar = true)}
              rows={calendarRows} onremove={remove} />
            <div class="footnote">Timed events with a place earn once they end, if your phone checked in within 200 m. A notification offers the check-in 10 minutes before. Check in by the start to earn all of it; later, only the time left counts. Taking a calendar out: now. Adding one: at {morning}.</div>
            {#if !onWindows && located === false}
              <div class="notice">
                <div class="ntext"><span class="cap">Precise location</span>Read once, when you tap Check in, and never sent anywhere. The place's address and your rough area (about 10 km) go to the phone's map lookup.</div>
                <button class="btn small fix" onclick={requestLocationAccess}>Allow</button>
              </div>
            {/if}
          {:else}
            <div class="footnote">{group.kind === "workout" ? "Minutes at your Workout heart rate or more, and every minute of a logged workout that isn't a walk," : "Steps"} from Health Connect, reported by your phone.</div>
          {/if}
          {#if note}<div class="footnote">{note}</div>{/if}

          {#if group.kind === "focus"}
            <div class="actions">
              {#if confirming}
                <button class="btn wide danger" onclick={async () => { if (await send({ DeleteSource: id })) back(); }}>Delete {group.name} now</button>
                <div class="footnote">Deleting applies now. Adding it back later waits for {morning}.</div>
              {:else}
                <button class="btn wide danger" onclick={() => (confirming = true)}>Delete source</button>
              {/if}
            </div>
          {/if}
        {/if}
      </div>
      {#if split}
        <div class="pane">
          <SiteField {taken} onadd={addSite} />
          {@render sites()}
        </div>
        <AppPicker members={listed} {taken} onadd={addApp} />
      {/if}
    </div>
  {/if}
</main>

{#snippet sites()}
  <EntryList title="Sites" empty="No sites yet" switches={false} onadd={split ? undefined : () => (adding = "site")}
    rows={rowsOf(siteMembers)} onremove={remove} />
{/snippet}

<AddEntrySheets mode={adding} games={false} members={listed} {taken} counting onclose={() => (adding = null)} onapps={addApps} onsite={addSite} />

{#if pickingCalendar}
  <PlansCalendarSheet chosen={members} {morning} onclose={() => (pickingCalendar = false)} onsave={saveCalendars} />
{/if}

{#if coloring}
  <ColorSheet title="{name || "New source"} color" current={color} fallback={id ? defaultColorOf(id) : null}
    onpick={pickColor} onclose={() => (coloring = false)} />
{/if}

<style>
  main { min-height: 100%; padding: 0 20px 12px; display: flex; flex-direction: column; gap: 10px; }
  .panes, .pane { flex: 1; display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .namerow { display: flex; gap: 10px; }
  .namerow input { flex: 1; min-width: 0; }
  .ratecard { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 12px 14px; display: flex; flex-direction: column; gap: 8px; }
  .rate { display: grid; grid-template-columns: minmax(130px, max-content) 1fr; gap: 14px; align-items: center; }
  .rtext { font-size: 14px; font-weight: 700; white-space: nowrap; }
  .rtext.preview { color: var(--muted); }
  .waiting { font-size: 12px; color: var(--goal); }
  .actions { margin-top: auto; display: flex; flex-direction: column; gap: 8px; }
  /* Wide: the group, its Sites, and the installed apps, each scrolling on its own. */
  main.split { height: 100%; min-height: 0; padding: 0 32px 24px; gap: 16px; }
  main.split .panes { min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, .8fr); gap: 24px; }
  main.split .pane { min-height: 0; overflow-y: auto; }
  main.solo { width: 100%; max-width: 640px; margin: 0 auto; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  input { height: 44px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); padding: 0 14px; font: 700 15px var(--font); }
  input:focus { outline: none; border-color: var(--voucher); }
  .footnote { font-size: 12px; color: var(--muted); line-height: 1.4; }
  .save { margin-top: auto; }
  .error { margin: 0; color: var(--danger-text); }
</style>
