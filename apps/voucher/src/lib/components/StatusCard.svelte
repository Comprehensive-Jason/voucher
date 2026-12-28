<script lang="ts">
  // The fixed-height card under the Voucher stack. Its height never changes between
  // states, so nothing below it moves (a muscle-memory rule). It gets as narrow as
  // 218px (a small phone, or a window just wide enough for three columns), so there
  // the timer shrinks and words it can do without (.opt) go whole, rather than an
  // ellipsis hiding a time.
  import { untrack } from "svelte";
  import { styleOf } from "$core/sources";
  import { tearLength, tearMinutes, type Mode, type Today } from "$core/types";

  let { mode, now, data }: { mode: Mode; now: number; data: Today } = $props();

  const left = $derived(data.unlockEndsAt ? Math.max(0, data.unlockEndsAt - now) : 0);
  const mmss = $derived(`${String(Math.floor(left / 60)).padStart(2, "0")}:${String(left % 60).padStart(2, "0")}`);
  const hm = (unix: number) => new Date(unix * 1000).toTimeString().slice(0, 5);
  // The bar drains from the start of this run of Vouchers to its end.
  const runFraction = $derived.by(() => {
    if (!data.unlockEndsAt) return 0;
    const start = data.unlockStartedAt ?? data.unlockEndsAt - data.unlockMinutes * 60;
    return Math.min(1, left / Math.max(1, data.unlockEndsAt - start));
  });
  // The bar slides when a tear moves the end, and then steps with the clock:
  // sliding each second's step, less than a pixel, would keep the screen
  // drawing for a third of the Unlock.
  const ends = $derived(data.unlockEndsAt);
  const endsSince = $derived.by(() => { void ends; return untrack(() => now); });
  const stepping = $derived(now - endsSince > 1);
  // How far through tonight's Curfew we are.
  const curfewFraction = $derived.by(() => {
    const mins = (t: string) => Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5));
    const d = new Date(now * 1000);
    const nowM = d.getHours() * 60 + d.getMinutes();
    const span = (mins(data.curfewEnd) - mins(data.curfewStart) + 1440) % 1440 || 1440;
    return Math.min(1, ((nowM - mins(data.curfewStart) + 1440) % 1440) / span);
  });
  const lost = $derived(data.log.filter((e) => e.kind === "earned" && !e.kept));
  const lastLost = $derived(lost.length ? new Date(lost[0].at).toTimeString().slice(0, 5) : null);
  // The source closest to its next Voucher, for the empty Bank, by its short
  // name so the line fits its two lines on a phone.
  const closest = $derived.by(() => {
    const ticking = data.sources.filter((s) => s.on && s.progress > 0);
    if (!ticking.length) return null;
    // By share done, as NextVoucher ranks them: steps and minutes don't compare.
    const best = ticking.reduce((a, b) => (b.progress / b.every > a.progress / a.every ? b : a));
    return { name: styleOf(best.id).short, color: styleOf(best.id).color, remaining: best.every - best.progress,
      unit: { tasks: "task minutes", workout: "zone minutes", steps: "steps", focus: "minutes", plans: "minutes" }[best.kind], fraction: best.progress / best.every };
  });
</script>

{#snippet curfewAt()}Curfew <span class="opt">at</span> {data.curfewStart}{/snippet}

<div class="card {mode}">
  {#if mode === "running"}
    <!-- Too long for one line beside the label on a phone, so how many were
         torn sits up here and when it locks sits beside the timer. -->
    <div class="row"><span class="cap" style="color: var(--spend)">Unlocked</span>
      <span class="mono small ellip">{#if data.unlockVouchers}{data.unlockVouchers} <span class="opt">{data.unlockVouchers === 1 ? "Voucher" : "Vouchers"}</span> torn{/if}</span></div>
    <div class="row timed"><span class="mono timer" style="--digits: {mmss.length}">{mmss}</span><span class="mono small ellip">{data.unlockEndsAt ? `locks ${hm(data.unlockEndsAt)}` : ""}</span></div>
    <div class="bar"><i class:stepping style="width: {runFraction * 100}%; background: var(--spend)"></i></div>
  {:else if mode === "curfew"}
    <div class="row"><span class="cap" style="color: var(--night-ink)">Curfew</span><span class="mono small ellip">{data.curfewStart} to {data.curfewEnd}</span></div>
    <div class="line big"><span class="roomy">Sleep well.</span> Opens at {data.curfewEnd}.</div>
    <div class="bar"><i style="width: {curfewFraction * 100}%; background: var(--night)"></i></div>
  {:else if mode === "full"}
    <div class="row"><span class="cap" style="color: var(--goal)">Bank full</span>
      <span class="mono small ellip">{#if lastLost}{lost.length} lost <span class="opt">at {lastLost}</span>{:else}{@render curfewAt()}{/if}</span></div>
    <div class="line">What you earn now is lost. {#if data.sickLeft === 0}<span class="opt">This sick Day has no more to tear.</span>{:else}<span class="opt">Take a break: tear</span><span class="brief">Tear</span> one off.{/if}</div>
    <div class="bar"><i style="width: 100%; background: var(--goal)"></i></div>
  {:else if mode === "empty"}
    <div class="row"><span class="cap" style="color: var(--ink)">Bank empty</span><span class="mono small ellip">{@render curfewAt()}</span></div>
    {#if closest}
      <div class="line"><span class="opt">Closest Voucher:</span><span class="brief">Closest:</span> {closest.remaining} more {closest.unit} in {closest.name}.</div>
      <div class="bar"><i style="width: {closest.fraction * 100}%; background: {closest.color}"></i></div>
    {:else}
      <div class="line">Finish a task or focus to earn your next Voucher.</div>
      <div class="bar"><i style="width: 0%"></i></div>
    {/if}
  {:else}
    <div class="row"><span class="cap">Locked</span><span class="mono small ellip">{@render curfewAt()}</span></div>
    <div class="line">{tearMinutes(data) > 0 ? `Unlock Distractions for ${tearLength(data)}.` : data.sickLeft === 0 ? "This sick Day has no more to tear." : "Curfew is about to start."}</div>
    <div class="bar"><i style="width: 0%"></i></div>
  {/if}
</div>

<style>
  .card { container: status / inline-size; height: 104px; border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 14px 16px; display: flex; flex-direction: column; justify-content: space-between; transition: background-color var(--t-base), border-color var(--t-base); }
  /* A running Unlock is salmon, as Unlocks are everywhere. */
  .card.running { background: var(--spend-wash); border-color: var(--spend-line); }
  .card.curfew { background: var(--night-bg); border-color: var(--night-voucher); }
  .card.full { background: var(--goal-wash); border-color: var(--goal-line); }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
  .row.timed { align-items: baseline; }
  .row > .cap { flex: none; }
  /* Never wraps into the label. */
  .small { font-size: 12px; color: var(--muted); min-width: 0; }
  /* As big as fits beside "locks 21:48" (90px with its gap); a mono digit is .6 of its size. */
  .timer { flex: none; font-size: clamp(24px, calc((100cqi - 90px) / (var(--digits) * .6)), 38px); font-weight: 700; line-height: 1; }
  .line { font-size: 15px; line-height: 1.35; text-wrap: balance; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .line.big { font-size: 20px; line-height: 1.2; font-weight: 700; }
  .stepping { transition: none; }
  .brief { display: none; }
  /* Curfew's line stays on one line, or it crowds the bar: "Sleep well." only
     where both fit (a maximized window or a tablet, never a phone). */
  @container status (max-width: 279px) { .roomy { display: none; } }
  @container status (max-width: 215px) {
    .opt { display: none; }
    .brief { display: inline; }
  }
</style>
