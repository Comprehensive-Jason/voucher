<script lang="ts">
  // A look at what Voucher puts outside the app, from today's real numbers:
  // the live wallpaper (drawn as VoucherWallpaper.kt draws it) and the watch
  // Tile (drawn as TileArt.kt in gen/android/wear draws it, so change them
  // together). The switches try both in other states. Only a preview: neither
  // is installed from here.
  // Opened from Rules' Extras, so it lives under /rules and Back returns there.
  import { onMount } from "svelte";
  import { Live } from "$lib/live.svelte";
  import { styleOf, unitOf } from "$core/sources";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import { tabHref } from "$lib/components/RulesTabs.svelte";
  import { wide } from "$core/wide.svelte";
  import { tearMinutes, type Today } from "$core/types";

  const live = new Live();
  onMount(() => live.start());
  type State = "now" | "curfew" | "empty" | "full";
  let trying = $state<State>("now");

  /** Today's numbers, changed to the state being tried. */
  const data = $derived.by((): Today | null => {
    const d = live.data;
    if (!d) return null;
    if (trying === "curfew") return { ...d, curfewActive: true };
    if (trying === "empty") return { ...d, bank: 0 };
    if (trying === "full") return { ...d, bank: d.bankLimit };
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
    .map((s) => ({ ...styleOf(s.id), id: s.id, earned: s.earned, share: Math.min(1, s.progress / s.every),
      left: `${Math.ceil(Math.max(0, s.every - s.progress)).toLocaleString("en-US")} ${unitOf(s.kind)}` }))
    .sort((a, b) => b.share - a.share)
    .slice(0, 3));
  /** The state's colors: the Voucher, its words, the ones behind it, and the Bank's ring. */
  const look = $derived.by(() => {
    const d = data;
    if (d?.curfewActive) return { fill: "var(--night-voucher)", ink: "var(--night-bright)", stack: ["var(--night-stack-1)", "var(--night-stack-2)"], edge: "var(--night)", track: "var(--night-raised)" };
    if (!d?.bank) return { fill: "var(--raised)", ink: "var(--muted)", stack: [], edge: "var(--voucher)", track: "var(--voucher-line)" };
    if (d.sickLeft === 0) return { fill: "var(--raised)", ink: "var(--sick)", stack: [], edge: "var(--voucher)", track: "var(--voucher-line)" };
    if (d.bank >= d.bankLimit) return { fill: "var(--goal)", ink: "var(--voucher-on)", edge: "var(--goal)", track: "var(--voucher-line)",
      stack: ["color-mix(in oklab, var(--goal) 70%, var(--ground))", "color-mix(in oklab, var(--goal) 42%, var(--ground))"] };
    return { fill: "var(--voucher)", ink: "var(--voucher-on)", stack: ["var(--voucher-deep)", "var(--voucher-deeper)"], edge: "var(--voucher)", track: "var(--voucher-line)" };
  });
  /** How much of the ring to draw: the Bank, or in Curfew how much of it has passed (half, when Curfew is only being tried). */
  const edgeShare = $derived.by(() => {
    const d = data;
    if (!d) return 0;
    if (!d.curfewActive) return Math.min(1, d.bank / (d.bankLimit || 24));
    if (!live.data?.curfewActive) return 0.5;
    const minutes = (t: string) => Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5));
    const start = minutes(d.curfewStart), since = (to: number) => (to - start + 1440) % 1440;
    const now = new Date();
    return Math.min(1, since(now.getHours() * 60 + now.getMinutes()) / (since(minutes(d.curfewEnd)) || 1440));
  });
  // Ticket.kt's Voucher, 330 across on a 454 screen: k is its size against Today's 116 px tall one.
  const T = { x: 62, y: 126, w: 330, h: 132, seam: 161, lift: 13.2, inset: 17, k: 132 / 116 };
  const holes = Array.from({ length: 8 }, (_, i) => (15 + i * 11.25) * T.k);
  /** The front Voucher (0) and as many behind it as the Bank holds, back one first. */
  const levels = $derived(Array.from({ length: 1 + Math.max(0, Math.min((data?.bank ?? 0) - 1, look.stack.length)) }, (_, k) => k).reverse());
  /** What tearing one gives, in 163 across at most: close to Curfew, when it
   *  ends, as the watch can't count the minutes down (TileArt). */
  const gives = $derived.by(() => {
    if (!data) return { words: "", size: 42, more: false };
    const words = tearMinutes(data) < data.unlockMinutes ? `to ${data.curfewStart}` : `${data.unlockMinutes} min`;
    return { words, size: Math.min(42, 163 / (0.57 * words.length)), more: !data.unlockEndsAt || tearMinutes(data) > 0 };
  });
  /** The row of small rings, centered: the Daily goal, then the sources. */
  const row = $derived.by(() => {
    const d = data;
    if (!d) return [];
    const rings = closest.map((s) => ({ id: s.id, size: 64, color: s.color, ink: "var(--ink)", share: s.share, count: s.earned }));
    if (d.goalTarget > 0) rings.unshift({ id: "goal", size: 72, color: "var(--goal)", ink: "var(--goal)", share: Math.min(1, d.goalDone / d.goalTarget), count: d.goalDone });
    let x = 227 - (rings.reduce((a, r) => a + r.size, 0) + 8 * (rings.length - 1)) / 2;
    return rings.map((r) => { const at = x + r.size / 2; x += r.size + 8; return { ...r, x: at }; });
  });
  const around = (r: number, share: number) => `${2 * Math.PI * r * share} ${2 * Math.PI * r}`;
</script>

<main class:wide={wide.on}>
  <PageHeader title="Wallpaper and watch" back={tabHref("extras")} backLabel="Back to Rules" />
  <div class="states">
    <ZoomSwitch label="State" options={[{ id: "now", label: "Now" }, { id: "curfew", label: "Curfew" }, { id: "empty", label: "Empty Bank" }, { id: "full", label: "Full Bank" }]} value={trying} onchange={(v) => (trying = v as State)} />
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
          <svg viewBox="0 0 454 454" role="img" aria-label="Watch Tile">
            <!-- The Bank, or how much of Curfew has passed, around the edge. Nothing drawn for none: a round cap on an empty arc is a dot. -->
            <circle cx="227" cy="227" r="219" fill="none" stroke={look.track} stroke-width="8" />
            {#if edgeShare > 0}<circle cx="227" cy="227" r="219" fill="none" stroke={look.edge} stroke-width="8" stroke-linecap="round" stroke-dasharray={around(219, edgeShare)} transform="rotate(-90 227 227)" />{/if}
            <!-- The Voucher: notches and dashes are cut out, through the ones behind too. -->
            {#each levels as n (n)}
              {@const y = T.y - T.lift * n}
              <mask id="tile-cut-{n}">
                <rect width="454" height="454" fill="white" />
                <circle cx={T.seam} cy={y} r={11 * T.k} />
                <circle cx={T.seam} cy={y + T.h} r={11 * T.k} />
                {#each n ? [0, n] : [0] as of}{#each holes as h}<rect x={T.seam - 1.25 * T.k} y={T.y - T.lift * of + h} width={2.5 * T.k} height={7.25 * T.k} rx={1.25 * T.k} />{/each}{/each}
              </mask>
              <rect x={T.x + T.inset * n} {y} width={T.w - 2 * T.inset * n} height={T.h} rx="19" fill={n ? look.stack[n - 1] : look.fill} mask="url(#tile-cut-{n})" />
            {/each}
            <g fill={look.ink} text-anchor="middle">
              <text x="111.5" y="201" class="num" font-size="56">{data.bank}</text>
              <text x="111.5" y="232" class="num light" font-size="23">/{data.bankLimit}</text>
              {#if data.curfewActive}
                <text x="276.5" y="209" class="num" font-size="48">{data.curfewEnd}</text>
              {:else if data.bank === 0}
                {#if closest[0]}
                  <text x="276.5" y="177" class="word" font-size="24">Next in</text>
                  <text x="276.5" y="223" class="num" font-size={Math.min(38, 195 / (0.57 * closest[0].left.length))} fill="var(--ink)">{closest[0].left}</text>
                {:else}<text x="276.5" y="205" class="word" font-size="38">None yet</text>{/if}
              {:else if data.sickLeft === 0}
                <text x="276.5" y="205" class="word" font-size="38">Sick Day</text>
              {:else}
                <text x={gives.more ? 260.5 : 276.5} y="207" class="num" font-size={gives.size}>{gives.words}</text>
                {#if gives.more}<path d="M2.2,1.2l8.6,4.8 -8.6,4.8z" transform="translate({268.5 + 0.285 * gives.size * gives.words.length} 180) scale(2)" />{/if}
              {/if}
            </g>
            <!-- The Daily goal, then the three sources closest to their next Voucher, with what each earned today. -->
            {#each row as r (r.id)}
              {@const band = r.size / 7.5}
              {@const radius = r.size / 2.8 + band / 2}
              <circle cx={r.x} cy="334" r={radius} fill="none" stroke="color-mix(in srgb, {r.color} 25%, var(--surface))" stroke-width={band} />
              <circle cx={r.x} cy="334" r={radius} fill="none" stroke={r.color} stroke-width={band} stroke-dasharray={around(radius, r.share)} transform="rotate(-90 {r.x} 334)" />
              <text x={r.x} y={334 + r.size * 0.14} text-anchor="middle" class="num" font-size={r.size * 0.38} fill={r.ink}>{r.count}</text>
            {/each}
          </svg>
        </div>
        <figcaption>Watch Tile: {data.curfewActive ? "how far into Curfew" : "the Bank"}, then today's goal{closest.length ? `, ${closest.map((s) => s.name).join(", ")}` : ""}</figcaption>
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
  .watch .num { font-family: var(--mono); font-weight: 700; letter-spacing: -.03em; }
  .watch .light { font-weight: 500; letter-spacing: 0; opacity: .75; }
  .watch .word { font-family: var(--font); font-weight: 700; }
  .watch circle { transition: stroke-dasharray var(--t-move) var(--ease-out), stroke var(--t-base); }
</style>
