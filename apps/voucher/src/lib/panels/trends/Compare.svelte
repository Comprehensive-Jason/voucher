<script lang="ts">
  // Did that change work? Pick a Marker (a rule change, a new term, a dose
  // change) and this compares the 14 Days before it with the 14 after,
  // skipping the first 3 after it while things settle. Then it checks luck:
  // how often two stretches the same length, anywhere else in your history,
  // differ by as much just from ordinary ups and downs. A change that random
  // stretches often match isn't evidence yet. The switcher in the strip
  // steps through the Markers by date, with the Marker's name on one line
  // above the table (sliding sideways when it's long, as rule changes'
  // names often are); the lines under the table say what was compared and
  // how likely luck is.
  import TrendCard from "$core/components/TrendCard.svelte";
  import ScrollCue from "$core/components/ScrollCue.svelte";
  import { fitsSlot } from "$core/fit.svelte";
  import { dayOfMoment, notes } from "$core/notes.svelte";
  import type { DayTotal } from "$core/types";
  import { finishedDays } from "$core/insights";
  import { shortDate } from "$core/time";
  import { wheelScroll } from "$core/wheel";
  import { MEASURES, SETTLE, measureOf, luck, same as alike, show, sides } from "$core/beforeAfter";

  let { history, firstDay }: { history: DayTotal[]; firstDay: string | undefined } = $props();
  let table = $state<HTMLDivElement>();
  /** The pinned Before and After line's height, so a row under it counts as above. */
  let headH = $state(0);
  const fit = fitsSlot();
  $effect(() => { notes.load(); });

  /** Settled Days only: today is still going. */
  const days = $derived(finishedDays(history, firstDay));
  const today = $derived(history.at(-1)?.day ?? "");
  const index = $derived(new Map(days.map((d, i) => [d.day, i])));
  /** Markers with at least a week of Days before them, newest first. */
  const choices = $derived(notes.markers.filter((m) => (index.get(dayOfMoment(m.at)) ?? -1) >= 7).slice().reverse());
  let pickedAt = $state<string | null>(null);
  /** Untouched, the newest Marker with enough Days after it to compare. */
  const ready = (m: { at: string }) => (index.get(dayOfMoment(m.at)) ?? Infinity) + SETTLE + 5 <= days.length;
  const marker = $derived(choices.find((m) => m.at === pickedAt) ?? choices.find(ready) ?? choices[0] ?? null);
  /** Where the shown Marker sits in `choices`: older ones come after it. */
  const pos = $derived(marker ? choices.indexOf(marker) : -1);

  const at = $derived(marker ? index.get(dayOfMoment(marker.at)) ?? null : null);
  const around = $derived(at === null ? { before: [], after: [] } : sides(days, at));
  const before = $derived(around.before);
  const after = $derived(around.after);
  const rows = $derived(MEASURES.filter((m) => m.table).map((m) => ({ ...m, a: m.of(before, {}), b: m.of(after, {}) })).filter((r) => r.a !== null && r.b !== null));

  /** How often other same-length stretches differ in Vouchers a Day by as much. */
  const luckNow = $derived(at === null ? null : luck(days, at, measureOf("earned")!));
  /** The settling-in Days left out, as "09-14 to 09-16". */
  const settled = $derived.by(() => {
    if (at === null) return "";
    const from = days[at]?.day, to = days[Math.min(days.length - 1, at + SETTLE - 1)]?.day;
    return `${from ? shortDate(from, today) : ""} to ${to ? shortDate(to, today) : ""}`;
  });
  const label = (m: { at: string }) => shortDate(dayOfMoment(m.at), today);
  /** Whether the table and its summary show (not an empty state). */
  const compared = $derived(choices.length > 0 && after.length >= 5);

  // The name's line: more of it out of view to the left, or to the right,
  // fades that edge (as the tab bar's page numbers do).
  let what = $state<HTMLElement>();
  let moreLeft = $state(false);
  let moreRight = $state(false);
  function measure() {
    if (!what) return;
    moreLeft = what.scrollLeft > 1;
    moreRight = what.scrollLeft + what.clientWidth < what.scrollWidth - 1;
  }
  $effect(() => {
    const el = what;
    if (!el) return;
    measure();
    el.addEventListener("scroll", measure, { passive: true });
    const resized = new ResizeObserver(measure);
    resized.observe(el);
    // The font arriving widens the name without resizing its line.
    document.fonts?.ready.then(measure);
    return () => { el.removeEventListener("scroll", measure); resized.disconnect(); };
  });
  // Each Marker's name starts from its beginning.
  $effect(() => {
    marker;
    if (what) { what.scrollLeft = 0; measure(); }
  });
</script>

{#snippet summary()}
  Left out {settled} to settle in.
{/snippet}

<TrendCard title="Before and after" nav={choices.length ? { label: marker ? label(marker) : "", back: pos >= 0 && pos < choices.length - 1, forward: pos > 0, onback: () => (pickedAt = choices[pos + 1].at), onforward: () => (pickedAt = choices[pos - 1].at) } : undefined} foot={compared ? summary : undefined}>
  {#if !choices.length}
    <p class="empty">Add a Marker with Today's Add Marker button (a new term, a dose change), or change a rule, and this compares the two weeks either side of it.</p>
  {:else}
    <p class="what" class:left={moreLeft} class:right={moreRight} bind:this={what} use:wheelScroll>{marker?.text}</p>
    {#if after.length < 5}
      <p class="empty">Too soon after this Marker: the after side needs {SETTLE + 5} Days, and it has {Math.max(0, days.length - (at ?? 0))}. Check back in a few Days.</p>
    {:else}
      <div class="frame" class:fit>
      <!-- Over the names, so the upper pill sits in the heading's empty corner, clear of Before however wide the numbers. -->
      <ScrollCue target={table} rows=".name" pinned={headH + 6} x="22%" />
      <div class="table" class:fit bind:this={table}>
        <span class="head"></span><span class="head cap h" bind:offsetHeight={headH}>Before</span><span class="head cap h">After</span><span class="head"></span>
        {#each rows as r (r.name)}
          {@const up = r.b! > r.a!}
          {@const same = alike(r, r.a!, r.b!)}
          {@const good = same || r.better === "neither" ? null : (up === (r.better === "up"))}
          <span class="name">{r.name}</span>
          <b class="mono">{show(r.a!, r)}</b>
          <b class="mono">{show(r.b!, r)}</b>
          <span class="arrow" class:good={good === true} class:bad={good === false} class:neutral={!same && good === null}>{same ? "=" : up ? "▲" : "▼"}</span>
        {/each}
      </div>
      </div>
      <!-- The card's conclusion: under the table, not in the summary line, so a short slot keeps it. -->
      {#if luckNow}<p class="foot verdict" class:unusual={luckNow.share <= 10}>{#if luckNow.share <= 10}<b>Likely real</b>: a swing this big shows up in only {luckNow.share}% of other stretches.{:else}<b>Could be chance</b>: swings this big show up in {luckNow.share}% of other stretches.{/if}</p>{/if}
    {/if}
  {/if}
</TrendCard>

<style>
  /* One line however long; a long name slides sideways under a finger, or
     the mouse wheel. Padding makes the line a bigger target for the finger,
     and the margin takes it back out of the layout. */
  .what { flex: none; margin-block: -8px; padding-block: 8px; font: 600 14px/1.3 var(--font); color: var(--ink); white-space: nowrap; overflow-x: auto; overscroll-behavior-x: contain; scrollbar-width: none; --fade: 28px; }
  .what::-webkit-scrollbar { display: none; }
  .what.left { mask-image: linear-gradient(to right, transparent, #000 var(--fade)); }
  .what.right { mask-image: linear-gradient(to left, transparent, #000 var(--fade)); }
  .what.left.right { mask-image: linear-gradient(to right, transparent, #000 var(--fade), #000 calc(100% - var(--fade)), transparent); }
  .frame { position: relative; display: flex; flex-direction: column; }
  .table { position: relative; display: grid; grid-template-columns: minmax(0, 1fr) auto auto 20px; gap: 6px 14px; align-items: center; font-size: 13.5px; }
  /* In a tablet slot (a third to two thirds high) the table takes the spare
     height and scrolls, rather than being cut off at the card's edge. Its
     heading and two rows always show, leaving the verdict under it room
     at a third's height; in a shorter slot the summary gives way first
     (TrendCard). */
  .frame.fit { flex: 1 1 0; min-height: 66px; margin-bottom: 4px; }
  .table.fit { flex: 1; min-height: 0; overflow-y: auto; overscroll-behavior-y: contain; scrollbar-width: none; align-content: start; }
  /* Its Before and After line stays put while the rows scroll under it, and covers the gaps
     around it, so the upper pill sits on it (ScrollCue). The margin under the frame is room,
     with the gap, for the lower pill. */
  .head { position: sticky; top: 0; z-index: 1; align-self: stretch; background: var(--surface); box-shadow: 7px 0 var(--surface), -7px 0 var(--surface), 0 6px var(--surface), 7px 6px var(--surface), -7px 6px var(--surface); }
  .table.fit::-webkit-scrollbar { display: none; }
  .h { text-align: right; color: var(--muted); }
  .name { color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .table b { text-align: right; font-size: 13.5px; }
  .table b:nth-of-type(2n) { color: var(--ink); }
  .arrow { text-align: center; font-size: 11px; color: var(--muted); }
  .arrow.good { color: var(--voucher); }
  .arrow.bad { color: var(--worse-text); }
  /* A change that's neither good nor bad (events): its arrow in ink. */
  .arrow.neutral { color: var(--ink); }
  .verdict { flex: none; }
  /* The summary under the verdict reads on as the same block, with no second rule. */
  .verdict + :global(.foot) { border-top: 0; padding-top: 0; margin-top: -8px; }
  /* The summary shows only where a third row of the table fits too. */
  .frame.fit:has(~ .verdict + :global(.foot:not([hidden]))) { min-height: 92px; }
  /* Beats the foot's own bold colour. */
  .verdict.unusual b { color: var(--voucher); }
</style>
