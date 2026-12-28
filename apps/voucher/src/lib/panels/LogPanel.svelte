<script lang="ts" module>
  import type { DaySummary as KeptDay } from "$core/types";
  /** The Log's last look at today, so it reopens filled (back from Rules, say) while it asks again. */
  const kept: { today: string | null; timeZone: string; shown: KeptDay | null } = { today: null, timeZone: "UTC", shown: null };
</script>

<script lang="ts">
  // The Log: one Day's earnings and Unlocks, newest first, with the moment
  // the Daily goal was met marked in place, and the night that led into the
  // Day at its wake-up (a moon in the sleep colour). A sick Day says so above
  // its entries, and is undone there once that's allowed.
  // Arrows step through past Days.
  // One line per entry, each naming its app ("Todoist, Weekly review"), the
  // same on the phone and the tablet. The card fills its slot and only the
  // rows scroll.
  import { onMount, untrack } from "svelte";
  import { shownByNotice } from "$core/health.svelte";
  import { selection } from "$core/selection.svelte";
  import { ledger, LEDGER_CHANGED } from "$core/api";
  import { POLL_MS } from "../live.svelte";
  import { serviceOf, sourceOf } from "$core/sources";
  import Marker, { type MarkerKind } from "$core/components/Marker.svelte";
  import { clock, dayLabel, hoursAndMinutes, shiftDay } from "$core/time";
  import type { DaySummary } from "$core/types";
  import ScrollCue from "$core/components/ScrollCue.svelte";
  import { edgeFade } from "$core/edgefade";
  import { fade } from "svelte/transition";
  import { ms } from "$core/motion";
  import TrendCard from "$core/components/TrendCard.svelte";
  import { dayOfMoment, notes, saysSick } from "$core/notes.svelte";
  import UndoSickSheet from "../components/UndoSickSheet.svelte";
  let list = $state<HTMLDivElement>();


  /** The Ledger keeps half a year of entries; older Days have totals only. */
  const OLDEST = 183;
  /** How far back the arrows go: not past the first Day with any history.
   *  None until the Ledger has said where that is. */
  let oldest = $state(0);

  let today = $state<string | null>(kept.today);
  let timeZone = $state(kept.timeZone);
  let back = $state(0);
  let shown = $state.raw<DaySummary | null>(kept.shown);
  let error = $state<string | null>(null);

  const day = $derived(today ? shiftDay(today, -back) : null);

  type Row = { time: string; title: string; color: string; value: string; tone: "earn" | "spend" | "lost" | "goal" | "note" | "sleep"; marker: MarkerKind; at?: string };
  const rows = $derived.by((): Row[] => {
    if (!shown) return [];
    const out: Row[] = [];
    // Markers, and the night that led into the Day (at its wake-up), sit
    // among the entries by time, newest first like them.
    const marks: { at: string; row: Row }[] = (shown.markers ?? []).filter((m) => !(shown!.sick && saysSick(m))).map((m) => ({ at: m.at, row: { time: clock(m.at, timeZone), title: m.text,
      color: "", value: "", tone: "note" as const, marker: m.rule ? "rule" as const : "note" as const, at: m.rule ? undefined : m.at } }));
    const s = shown.sleep;
    if (s) marks.push({ at: s.wake, row: { time: clock(s.wake, timeZone), title: `Slept ${clock(s.bedtime, timeZone)} to ${clock(s.wake, timeZone)}, ${hoursAndMinutes(s.asleep)}`,
      color: "var(--sleep)", value: "", tone: "sleep", marker: "sleep" } });
    marks.sort((a, b) => Date.parse(b.at) - Date.parse(a.at));
    // A long task or a long focus session logs several Vouchers at the same
    // moment; the milestone goes above the first of them only.
    let goalShown = false;
    for (const e of shown.log) {
      while (marks.length && Date.parse(marks[0].at) > Date.parse(e.at)) out.push(marks.shift()!.row);
      if (!goalShown && shown.goal_met_at && e.at === shown.goal_met_at && e.kind === "earned") {
        goalShown = true;
        // The milestone sits just above the earning that met the goal.
        out.push({ time: clock(e.at, timeZone), title: shown.sick ? "Daily goal met" : `Daily goal met · Streak: ${shown.streak} ${shown.streak === 1 ? "Day" : "Days"}`, color: "var(--goal)", value: "", tone: "goal", marker: "goal" });
      }
      if (e.kind === "earned") {
        const s = sourceOf(e.task);
        // Tasks name the app they were finished in, Todoist or ClickUp.
        const id = e.task.split(":")[0];
        const app = id === "todoist" || id === "clickup" ? serviceOf(id).name : s.name;
        // One line per entry, so every entry names its app; a Voucher a full Bank lost says so.
        const title = `${app}, ${e.title || "a task"}${e.kept ? "" : " (Bank full, lost)"}`;
        out.push({ time: clock(e.at, timeZone), title,
          color: s.color, value: e.kept ? "+1" : "+0", tone: e.kept ? "earn" : "lost", marker: e.kept ? "source" : "lost" });
      } else if (e.kind === "gap") {
        const mins = Math.round((new Date(e.until).getTime() - new Date(e.at).getTime()) / 60000);
        out.push({ time: clock(e.at, timeZone), title: `${e.device}, Voucher was off for ${mins >= 60 ? `${Math.floor(mins / 60)} h ${mins % 60} min` : `${mins} min`}`,
          color: "var(--danger)", value: "", tone: "lost", marker: "gap" });
      } else {
        out.push({ time: clock(e.at, timeZone), title: `Unlocked ${e.minutes} min · ${e.tickets} ${e.tickets === 1 ? "Voucher" : "Vouchers"} torn`,
          color: "var(--spend)", value: `−${e.tickets}`, tone: "spend", marker: "redeemed" });
      }
    }
    for (const m of marks) out.push(m.row);
    return out;
  });

  let now = $state(Date.now());
  /** The sick Day whose undo is being asked about. */
  let undoing = $state<string | null>(null);
  /** Whether the sick Day shown can be undone: the Ledger's own two conditions. */
  const clockDay = $derived(dayOfMoment(new Date(now).toISOString()));
  const undoable = $derived(!!shown?.sick && Date.parse(shown.sick.undo_from) <= now && clockDay > shown.sick.marked_on);
  /** Whether the Day named is the Day shown: not while a step loads, nor from a new Day's start until the Ledger has answered. */
  const settled = $derived(today === clockDay && shown?.day === day);
  // Undone on another device, or no longer the Day shown: nothing is left to ask.
  $effect(() => { if (undoing && !(undoable && settled && shown?.day === undoing)) undoing = null; });

  // Answers can come back out of order (a step, then another, or a poll
  // meanwhile), and a late one would show a Day already left. So each is
  // numbered by when it was asked, and one asked before the newest answer is dropped.
  let asked = 0, told = 0, drawn = 0;
  async function load() {
    const n = ++asked;
    try {
      // Asked every time, so the Log moves on when a new Day starts.
      const status = await ledger<{ today: DaySummary; settings: { time_zone: string }; first_day?: string }>("GET", "/status");
      if (n < told) return;
      told = n;
      // The first Day bounds the arrows before this Day is asked for, so a
      // step taken before it was known lands on it rather than before it.
      oldest = !status.first_day ? OLDEST : Math.min(OLDEST, Math.max(0, Math.round((Date.parse(`${status.today.day}T12:00:00Z`) - Date.parse(`${status.first_day}T12:00:00Z`)) / 86_400_000)));
      // A past Day stays the one shown when a new Day starts, a step further back.
      if (today && back > 0) back = Math.max(0, back + Math.round((Date.parse(`${status.today.day}T12:00:00Z`) - Date.parse(`${today}T12:00:00Z`)) / 86_400_000));
      today = status.today.day;
      back = Math.min(back, oldest);
      const d = shiftDay(status.today.day, -back);
      const answer = await ledger<DaySummary>("GET", `/day?date=${d}`);
      if (n < drawn) return;
      drawn = n;
      timeZone = status.settings.time_zone;
      shown = answer;
      if (d === today) Object.assign(kept, { today, timeZone, shown });
      error = null;
    } catch (e) {
      if (n >= drawn) error = String(e);
    }
  }

  function step(by: number) {
    back = Math.min(oldest, Math.max(0, back + by));
    load();
    share();
  }
  /** The Day this Log moved to, for the other cards (null for today). */
  function share() {
    if (today) selection.set("log", { day: back === 0 ? null : shiftDay(today, -back), picked: false });
  }
  // A Day picked on another card opens here too.
  $effect(() => {
    selection.seq;
    untrack(() => {
      if (selection.from === "log" || !today) return;
      const want = selection.day ?? today;
      const next = Math.min(OLDEST, Math.max(0, Math.round((Date.parse(`${today}T12:00:00Z`) - Date.parse(`${want}T12:00:00Z`)) / 86_400_000)));
      if (next !== back) { back = next; load(); }
    });
  });

  // Markers are added from the Marker button beside the status card; the Log
  // lists them among the entries and can remove one written by hand. One
  // added shows here at once, not at the next poll.
  let markers = notes.markers;
  $effect(() => {
    const now = notes.markers;
    if (now === markers) return;
    markers = now;
    untrack(load);
  });
  /** Removing one changes notes.markers, which asks for the Day again above. */
  async function removeMarker(at: string) {
    await notes.remove(at);
  }

  // The Log keeps itself current, a past Day too: another device can undo a
  // sick one, and what it's called changes when a new Day starts.
  onMount(() => {
    load();
    const again = () => { now = Date.now(); load(); };
    const timer = setInterval(again, POLL_MS);
    window.addEventListener(LEDGER_CHANGED, again);
    return () => { clearInterval(timer); window.removeEventListener(LEDGER_CHANGED, again); };
  });
</script>

<!-- The date switcher is the card's title; the name "Log" is on its tab. -->
<TrendCard title="Log"
  nav={{ label: day && today ? dayLabel(day, today) : "", back: back < oldest, forward: back > 0, onback: () => step(1), onforward: () => step(-1) }}
  today={{ show: back > 0, onclick: () => { back = 0; load(); share(); } }}>

  {#if error && !shownByNotice(error)}
    <p class="error">{error}</p>
  {:else if shown}
    <div class="frame">
    {#if shown.sick}
      <div class="sickday">
        <Marker kind="sick" /><b>Sick Day</b>
        {#if undoable}<button class="btn small" disabled={!settled} onclick={() => (undoing = shown!.day)}>Undo</button>
        {:else}<span class="mono time">Undo after {clock(shown.sick.undo_from, timeZone)}</span>{/if}
      </div>
    {/if}
    <ScrollCue target={list} />
    <!-- A different Day's rows fade in, rather than replacing these at once. -->
    {#key day}
    <div class="rows scrolly" bind:this={list} in:fade={{ duration: ms("base") }}>
      {#each rows as r}
        <div class="row">
          <span class="mono time">{r.time}</span>
          <span class="dot"><Marker kind={r.marker} color={r.color} /></span>
          <span class="title hscroll" class:goal={r.tone === "goal"} use:edgeFade={r.title}>{r.title}</span>
          {#if r.at}
            <button class="iconbtn small bare drop" aria-label="Remove this Marker" onclick={() => removeMarker(r.at!)}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg>
            </button>
          {:else}
            <span class="mono value {r.tone}">{r.value}</span>
          {/if}
        </div>
      {:else}
        <p class="empty">{shown.earned > 0 ? "Only this Day's totals are kept now." : "Nothing earned or unlocked this Day."}</p>
      {/each}
    </div>
    {/key}
    </div>
  {/if}
</TrendCard>

<!-- Follows the Day as it's loaded again, so the Streak it promises is current. -->
{#if undoing && settled && shown?.sick && shown.day === undoing}<UndoSickSheet day={shown} name={dayLabel(undoing, today ?? undoing)} onundone={(of) => { if (undoing === of) undoing = null; load(); }} onclose={() => (undoing = null)} />{/if}

<style>
  /* About the whole Day, so above its entries rather than among them. */
  .sickday { flex: none; display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 5px 6px 5px 12px; margin-bottom: 4px; border-radius: 12px; background: var(--raised); color: var(--sick); font-size: 13px; }
  .sickday b { flex: 1; }
  .sickday .time { padding-right: 6px; }
  .earn { color: var(--voucher); }
  /* An Unlock's minus count, in the salmon Unlocks and torn Vouchers have everywhere. */
  .spend { color: var(--spend); }
  /* Only the rows scroll (and bounce at either end); the heading sits
     above them, outside the scrolling part. */
  .frame { position: relative; display: flex; flex-direction: column; flex: 1; min-height: 0; }
  .rows { position: relative; display: flex; flex-direction: column; flex: 1; min-height: 0; margin-right: -8px; padding-right: 8px; }
  /* One line per entry; a long one scrolls sideways rather than wrapping
     or being cut off, its hidden end faded (theme.css .hscroll). */
  .row { display: grid; grid-template-columns: 44px 12px minmax(0, 1fr) 32px; gap: 10px; align-items: center; padding: 9px 0; border-bottom: 1px solid var(--well); }
  .time { font-size: 12px; color: var(--muted); }
  .dot { display: flex; align-items: center; justify-content: center; }
  /* 13px, half a size under the other lists, so a phone fits most lines whole. */
  /* As tall as its row, padding out over the row's own, so a sideways
     swipe anywhere on a row too long to fit scrolls it rather than turning
     the page. A row that fits lets the swipe turn the page. */
  .title { min-width: 0; margin-block: -9px; padding-block: 9px; font-size: 13px; line-height: 1.3; --fade: 20px; }
  .title.goal { color: var(--goal); }
  /* Keeps a Marker's row as tall as the others. */
  .drop { margin: -8px 0; }
  .value { font-size: 13px; font-weight: 500; text-align: right; }
  .value.lost { color: var(--muted); }
  .error { color: var(--goal); }
</style>
