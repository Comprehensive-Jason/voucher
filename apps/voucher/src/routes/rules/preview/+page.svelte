<script lang="ts">
  // A look at what Voucher puts outside the app, from today's real numbers:
  // the live wallpaper (drawn as VoucherWallpaper.kt draws it) and the watch
  // Tile proposed for the Galaxy Watch (the Bank as the outer ring, the three
  // sources closest to their next Voucher as rings inside it). The switches
  // try it in other states. Only a preview: neither is installed from here (the Tile is BankTileService.kt in gen/android/wear).
  // Opened from Rules' Extras, so it lives under /rules and Back returns there.
  import { onMount } from "svelte";
  import { Live } from "$lib/live.svelte";
  import { styleOf } from "$core/sources";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import { wide } from "$core/wide.svelte";
  import type { Today } from "$core/types";

  const live = new Live();
  onMount(() => live.start());
  type Look = "now" | "curfew" | "empty" | "full";
  let look = $state<Look>("now");

  /** Today's numbers, changed to the state being tried. */
  const data = $derived.by((): Today | null => {
    const d = live.data;
    if (!d) return null;
    if (look === "curfew") return { ...d, curfewActive: true };
    if (look === "empty") return { ...d, bank: 0 };
    if (look === "full") return { ...d, bank: d.bankLimit };
    return d;
  });

  // ---- The wallpaper, as VoucherWallpaper.kt paints it ----
  let canvas = $state<HTMLCanvasElement>();
  $effect(() => {
    const d = data, c = canvas;
    if (!d || !c) return;
    const g = c.getContext("2d")!;
    const w = c.width, h = c.height;
    const curfew = d.curfewActive;
    // A canvas can't read var(), so the tokens are looked up (VoucherColors.kt mirrors them).
    const css = getComputedStyle(c), token = (name: string) => css.getPropertyValue(name).trim();
    g.fillStyle = token(curfew ? "--night-bg" : "--ground");
    g.fillRect(0, 0, w, h);
    const limit = d.bankLimit || 24;
    const top = h - h * Math.min(1, Math.max(0, d.bank / limit)) * 0.62;
    let parts = d.sources.filter((s) => s.earned > 0).map((s) => ({ color: styleOf(s.id).color, n: s.earned }));
    if (!parts.length) parts = [{ color: token("--faint"), n: 1 }];
    const total = parts.reduce((a, p) => a + p.n, 0);
    let x = 0;
    for (const p of parts) {
      const bw = (w * p.n) / total;
      g.globalAlpha = curfew ? 110 / 255 : 95 / 255;
      g.fillStyle = curfew ? token("--night-voucher") : p.color;
      g.fillRect(x, top, bw, h - top);
      x += bw;
    }
    g.globalAlpha = 70 / 255;
    g.fillStyle = token(curfew ? "--night" : "--ink");
    g.fillRect(0, top, w, h * 0.003);
    g.globalAlpha = 0.8;
    g.fillStyle = token("--ink");
    g.font = `700 ${w * 0.035}px "JetBrains Mono", monospace`;
    let line = `${d.bank} of ${limit} in the Bank`;
    if (d.goalTarget > 0) line += `  ·  today ${d.goalDone} of ${d.goalTarget}`;
    if (d.streakDays > 0) line += `  ·  ${d.streakDays} day streak`;
    if (curfew) line += "  ·  Curfew";
    // Narrowed to fit between the margins, and never lower than the gesture bar's top.
    const room = w * 0.88, long = g.measureText(line).width;
    if (long > room) g.font = `700 ${(w * 0.035 * room) / long}px "JetBrains Mono", monospace`;
    g.fillText(line, w * 0.06, Math.min(top - h * 0.015, h * 0.95));
    g.globalAlpha = 1;
  });

  // ---- The watch Tile ----
  /** The three switched-on sources closest to their next Voucher, with how far along each is. */
  const closest = $derived((data?.sources ?? [])
    .filter((s) => s.on && s.every > 1)
    .map((s) => ({ ...styleOf(s.id), share: Math.min(1, s.progress / s.every) }))
    .sort((a, b) => b.share - a.share)
    .slice(0, 3));
  const ring = (r: number, share: number) => {
    const c = 2 * Math.PI * r;
    return { r, share, dash: `${c * share} ${c}` };
  };
  const bank = $derived(ring(88, data ? data.bank / (data.bankLimit || 24) : 0));
</script>

<main class:wide={wide.on}>
  <PageHeader title="Wallpaper and watch" back={wide.on ? "/rules" : "/rules/extras"} backLabel="Back to Rules" />
  <div class="states">
    <ZoomSwitch label="State" options={[{ id: "now", label: "Now" }, { id: "curfew", label: "Curfew" }, { id: "empty", label: "Empty Bank" }, { id: "full", label: "Full Bank" }]} value={look} onchange={(v) => (look = v as Look)} />
  </div>
  <p class="note">A preview from today's numbers. The wallpaper is installed with the app and chosen in Android's wallpaper picker; the watch Tile comes with the Galaxy Watch app.</p>
  {#if data}
    <div class="row">
      <figure>
        <!-- The S24 Ultra's screen shape, at a third of its pixels. -->
        <div class="phone"><canvas bind:this={canvas} width="480" height="1040"></canvas></div>
        <figcaption>Live wallpaper: the Bank as a fill in today's source colors</figcaption>
      </figure>
      <figure>
        <div class="watch" class:night={data.curfewActive}>
          <svg viewBox="0 0 200 200" role="img" aria-label="Watch Tile">
            <!-- The Bank, the outer ring. -->
            <circle cx="100" cy="100" r={bank.r} fill="none" stroke="var(--voucher-line)" stroke-width="12" />
            <!-- Nothing drawn for none: a round cap on an empty arc is a dot. -->
            {#if bank.share > 0}<circle cx="100" cy="100" r={bank.r} fill="none" stroke={data.curfewActive ? "var(--night)" : "var(--voucher)"} stroke-width="12" stroke-linecap="round" stroke-dasharray={bank.dash} transform="rotate(-90 100 100)" />{/if}
            <!-- The three sources closest to their next Voucher, inside it. -->
            {#each closest as s, i}
              {@const r = ring(68 - i * 15, s.share)}
              <circle cx="100" cy="100" r={r.r} fill="none" stroke={s.color} stroke-opacity=".22" stroke-width="9" />
              {#if r.share > 0}<circle cx="100" cy="100" r={r.r} fill="none" stroke={s.color} stroke-width="9" stroke-linecap="round" stroke-dasharray={r.dash} transform="rotate(-90 100 100)" />{/if}
            {/each}
            <text x="100" y="104" text-anchor="middle" class="big">{data.bank}</text>
            <text x="100" y="122" text-anchor="middle" class="small">of {data.bankLimit}</text>
          </svg>
        </div>
        <figcaption>Watch Tile: the Bank outside; inside, {closest.map((s) => s.name).join(", ") || "your sources"}</figcaption>
      </figure>
    </div>
  {:else}
    <p class="note">Loading today's numbers…</p>
  {/if}
</main>

<style>
  main { padding: 0 20px 28px; display: flex; flex-direction: column; gap: 16px; }
  main.wide { padding: 0 32px 28px; }
  .states { display: flex; }
  .note { margin: 0; color: var(--muted); font-size: 14px; }
  .row { display: flex; flex-wrap: wrap; gap: 40px; align-items: flex-start; }
  figure { margin: 0; display: flex; flex-direction: column; gap: 10px; align-items: center; }
  figcaption { font-size: 13px; color: var(--muted); max-width: 300px; text-align: center; }
  .phone { width: 240px; aspect-ratio: 480 / 1040; border-radius: 28px; overflow: hidden; border: 6px solid var(--line); }
  .phone canvas { width: 100%; height: 100%; display: block; }
  .watch { width: 260px; aspect-ratio: 1; border-radius: 50%; background: #000; border: 10px solid var(--line); /* ui-lint-allow color: a watch face is black glass in either theme */ padding: 14px; box-sizing: border-box; }
  .watch svg { width: 100%; height: 100%; display: block; }
  .watch .big { font: 700 34px var(--font); fill: var(--ink); }
  .watch .small { font: 600 12px var(--mono); fill: var(--muted); }
  .watch circle { transition: stroke-dasharray var(--t-move) var(--ease-out), stroke var(--t-base); }
</style>
