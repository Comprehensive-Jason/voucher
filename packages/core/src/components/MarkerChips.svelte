<script lang="ts">
  // One-tap Markers for life events ("Sick", "New term"), so Before and after
  // can compare the Days either side of them. A tap adds a Marker for now,
  // which the Ledger files under today's Day; the chip then shows a check and
  // tapping it again takes the Marker back. "Other…" opens a small field for anything else. A
  // Marker already written today (here, in the Log, or on another device) shows
  // as added too. Looks like the "Why now?" chips (ReasonChips); a darker
  // surface can tint them with --chip-bg, --chip-line, and --chip-ink.
  //
  // With `onsick`, "Sick" goes one step further: once added, it asks whether
  // to make the Day a sick Day (Voucher only: Counterfoil can't mark one).
  // On a sick Day the chip takes that color and a plus, and a tap opens the
  // sick Day again instead of taking the Marker back.
  import { fade } from "svelte/transition";
  import { tick } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { ms } from "../motion";
  import { MARKER_CHOICES, SICK, dayNow, notes } from "../notes.svelte";
  import { actionFailed } from "../toast.svelte";

  let { choices = MARKER_CHOICES, sick = false, onsick }: {
    choices?: string[];
    /** Whether today is a sick Day. */
    sick?: boolean;
    /** Opens the sick Day's question, with the Marker the tap added, or a sick Day itself. */
    onsick?: (marker?: string) => void;
  } = $props();

  const key = (text: string) => text.trim().toLowerCase();
  /** Taps still on their way to the Ledger, shown as added meanwhile: key to words. */
  const sending = new SvelteMap<string, string>();
  let failed = false;
  /** The Marker added last, by its moment. */
  let last: string | undefined;
  /** The "Other…" field, for a message by it. */
  let field = $state<HTMLInputElement>();
  let writing = $state(false);
  let draft = $state("");

  // Afresh: another device may have added or removed one since.
  $effect(() => { notes.load(true); });

  /** Today's hand-written Markers, by key, and their own words. */
  const mine = $derived(notes.on(dayNow()).filter((m) => !m.rule));
  const today = $derived(new Map(mine.map((m) => [key(m.text), m.text])));
  const added = (text: string) => today.has(key(text)) || sending.has(key(text));
  /** Today's Markers that aren't one of the choices: "Other…" entries, and any from the Log. */
  const others = $derived([...new Map([...today, ...sending])].filter(([k]) => !choices.some((c) => key(c) === k)).map(([, text]) => text));

  /** Adds a Marker; returns the error if it didn't save. */
  async function add(text: string): Promise<unknown> {
    text = text.trim();
    if (!text || added(text)) return null;
    failed = false;
    let error: unknown = null;
    sending.set(key(text), text);
    try { last = await notes.add(text); } catch (e) { failed = true; error = e; }
    sending.delete(key(text));
    return error;
  }

  /** Takes a tapped choice back: removes today's Markers with those words. */
  async function undo(text: string) {
    if (sending.has(key(text))) return;
    failed = false;
    try { for (const m of mine.filter((m) => key(m.text) === key(text))) await notes.remove(m.at); } catch (e) { failed = true; actionFailed(e, "That Marker is still there. Tap it again."); }
  }
  /** Whether this chip stands for today's sick Day. */
  const sickDay = (text: string) => !!onsick && sick && text === SICK;
  /** A chip that didn't save says so beside it. */
  async function toggle(text: string) {
    if (sickDay(text)) return onsick?.();
    if (added(text)) return undo(text);
    const error = await add(text);
    if (error) actionFailed(error, "That Marker didn't save. Tap it again.");
    else if (text === SICK) onsick?.(last);
  }

  /** Saves "Other…"; if the Ledger can't be reached, the words come back to try again. */
  async function save() {
    const text = draft.trim();
    if (!text) return;
    draft = ""; writing = false;
    const error = await add(text);
    if (failed) {
      draft = text; writing = true;
      await tick();
      actionFailed(error, "That Marker didn't save. Save it again.", field);
    }
  }
</script>

{#snippet check()}
  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
{/snippet}

{#snippet plus()}
  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="4.5" aria-hidden="true"><path d="M12 4v16M4 12h16" /></svg>
{/snippet}

<div class="markerchips">
  <div class="chips">
    {#each choices as c (c)}
      {@const day = sickDay(c)}
      {@const on = day || added(c)}
      <button class:on class:sick={day} aria-pressed={on} title={day ? "Today is a sick Day" : on ? "Tap again to take it back" : undefined} onclick={() => toggle(c)}>{#if day}{@render plus()}{:else if on}{@render check()}{/if}{c}</button>
    {/each}
    {#each others as text (text)}
      <button class="on" aria-pressed="true" title="{text}: tap again to take it back" onclick={() => undo(text)}>{@render check()}<span class="ellip">{text}</span></button>
    {/each}
    {#if !writing}
      <button onclick={() => (writing = true)}>Other…</button>
    {/if}
  </div>
  {#if writing}
    <form class="write" in:fade={{ duration: ms("base") }} onsubmit={(e) => { e.preventDefault(); save(); }}>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:this={field} bind:value={draft} maxlength="200" placeholder="What changed?" aria-label="A Marker for today" autofocus
        onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); writing = false; draft = ""; } }} />
      <button class="btn small" type="submit" disabled={!draft.trim()}>Save</button>
    </form>
  {/if}
</div>

<style>
  .markerchips { display: flex; flex-direction: column; gap: 8px; }
  /* The "Why now?" chips' shape (ReasonChips); added ones fill with the Markers' cream. */
  .chips button { display: inline-flex; align-items: center; gap: 5px; max-width: 100%; transition: background-color var(--t-base), color var(--t-base), border-color var(--t-base), var(--press); }
  .chips button.on { background: var(--marker); border-color: var(--marker); color: var(--marker-on); cursor: default; }
  .chips button.sick { background: var(--sick); border-color: var(--sick); color: var(--sick-on); cursor: pointer; }
  .chips button svg { flex: none; }
  .write { display: flex; gap: 8px; }
  .write input { flex: 1; min-width: 0; height: 34px; padding: 0 12px; border-radius: 11px; border: 1px solid var(--chip-line, var(--line)); background: var(--chip-bg, var(--raised)); color: var(--ink); font: 500 14px var(--font); }
  .write input:focus { outline: none; border-color: var(--marker); }
  .write .btn { background: var(--chip-bg, var(--raised)); border-color: var(--chip-line, var(--line)); }
</style>
