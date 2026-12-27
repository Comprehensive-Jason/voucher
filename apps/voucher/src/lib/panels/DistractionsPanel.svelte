<script lang="ts">
  // Rules, Distractions: the blocklists. Switching one on applies now;
  // switching one off waits for 06:00.
  import { shownByNotice } from "$core/health.svelte";
  import { actionFailed } from "$core/toast.svelte";
  import { onMount } from "svelte";
  import { sheet } from "$core/sheet.svelte";
  import { ledger, premadeList, premadeNow, RULES_CHANGED, sameAnswer, statusNow } from "$core/api";
  import Switch from "$core/components/Switch.svelte";
  import RulesColumn from "../components/RulesColumn.svelte";
  import RulesCard from "../components/RulesCard.svelte";
  import Tag from "$core/components/Tag.svelte";
  import ColorSheet from "../components/ColorSheet.svelte";
  import { summary } from "$core/blocklists";
  import { hhmm } from "../rules";
  import type { Status } from "$core/types";

  let status = $state.raw<Status | null>(statusNow());
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);

  // A to Z; the Premade tag already says which ones Voucher filled in.
  const lists = $derived(status ? Object.entries(status.settings.blocklists).sort(([a, x], [b, y]) => (x.name || a).localeCompare(y.name || b)) : []);
  const waitingOff = (id: string) => status?.pending.some(([c]) => (c as any).BlocklistOn?.id === id && !(c as any).BlocklistOn.on);

  async function load() {
    try { { const s = await ledger<Status>("GET", "/status"); if (!sameAnswer(s, status)) status = s; } error = null; } catch (e) { error = String(e); }
    // A list with a Reset waiting opens showing what it will change, so have
    // the shipped list ready before it's tapped.
    for (const [c] of status?.pending ?? []) {
      const id = (c as any).ResetBlocklist;
      if (id && !premadeNow(id)) premadeList(id);
    }
  }
  async function toggle(id: string, on: boolean) {
    try {
      const effect = await ledger<"Now" | { At: string }>("POST", "/change", { BlocklistOn: { id, on } });
      note = effect === "Now" ? "Applied now." : `Switches off at ${hhmm(status!.settings.morning_boundary)}.`;
      await load();
    } catch (e) { actionFailed(e, "The Ledger turned this change down."); }
  }

  /** The blocklist whose color is being picked. */
  let coloring = $state<string | null>(null);
  /** Its color dot, for a message if the Ledger turns the color down. */
  let colorDot: Element | null = null;
  async function setColor(id: string, color: string | null) {
    coloring = null;
    if (!color) return;
    try { await ledger("POST", "/change", { BlocklistColor: { id, color } }); await load(); } catch (e) { actionFailed(e, "The Ledger turned this color down.", colorDot); }
  }

  onMount(() => {
    // Fresh answers once the page has slid in ($core/sheet.svelte.ts).
    const cancel = sheet.afterSlide(load);
    // Reload when a change is made anywhere on Rules.
    window.addEventListener(RULES_CHANGED, load);
    return () => { cancel(); window.removeEventListener(RULES_CHANGED, load); };
  });

  /** On the tablet each panel is a column with its own heading. */
  let { heading = false }: { heading?: boolean } = $props();
</script>

<RulesColumn title="Distractions" label="Blocklists" count={status ? `${lists.filter(([, l]) => l.on).length} on` : undefined} column={heading}>
  {#if error && !shownByNotice(error)}<p class="error">{error}</p>{/if}
  {#if status}
    {#each lists as [id, list] (id)}
      <RulesCard row>
        <button class="dot pressdim" style="background: {list.color}" aria-label="{list.name} color" onclick={(e) => { coloring = id; colorDot = e.currentTarget; }}></button>
        <a class="open" href="/rules/distractions/edit?id={id}" aria-label="Edit {list.name} blocklist">
          <span class="rowtext">
            <span class="rowname">{list.name}</span>
            <!-- The tag sits on this line, since a long name leaves it no room. A waiting change needs the line to itself. -->
            <span class="about">
              {#if waitingOff(id)}<span class="rowsub warn">Off at {hhmm(status.settings.morning_boundary)}</span>
              {:else}<Tag premade={list.premade} /><span class="rowsub">{summary(list)}</span>{/if}
            </span>
          </span>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--muted)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6" /></svg>
        </a>
        <Switch on={list.on} label="{list.name} blocklist {list.on ? 'on' : 'off'}" onchange={(on) => toggle(id, on)} />
      </RulesCard>
    {/each}
    <a class="btn wide" href="/rules/distractions/new">
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>New blocklist
    </a>
    <div class="footnote">Switching on: now. Off: at {hhmm(status.settings.morning_boundary)}.</div>
    {#if note}<div class="footnote">{note}</div>{/if}
  {/if}
</RulesColumn>

{#if coloring && status?.settings.blocklists[coloring]}
  {@const list = status.settings.blocklists[coloring]}
  <ColorSheet title="{list.name} color" current={list.color} onpick={(c) => setColor(coloring!, c)} onclose={() => (coloring = null)} />
{/if}

<style>
  .open { flex: 1; min-width: 0; min-height: 40px; display: flex; align-items: center; gap: 12px; color: var(--ink); text-decoration: none; }
  /* The color dot opens the color picker; its tap area is bigger than it looks. */
  .dot { position: relative; width: 14px; height: 14px; border-radius: 50%; flex-shrink: 0; border: 0; padding: 0; cursor: pointer; }
  /* A 30 px target around the 14 px dot: a shadow is drawn but not tapped, so the room is a box of its own. */
  button.dot::before { content: ""; position: absolute; inset: -8px; }
  .dot:focus-visible { outline-offset: 3px; }
  /* As high as the tag (its text, padding, and border) at any text size, so a row keeps its height when a waiting change replaces it. */
  .about { container-type: inline-size; display: flex; align-items: center; gap: 8px; font-size: 11px; min-height: calc(1lh + 6px); }
  /* In a narrow window only "App …" would fit beside the tag, so the summary goes. */
  @container (max-width: 135px) { .rowsub:not(.warn) { display: none; } }
  .footnote { font-size: 12px; color: var(--muted); line-height: 1.4; }
  .error { margin: 0; color: var(--danger-text); }
</style>
