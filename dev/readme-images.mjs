#!/usr/bin/env node
// Draws the README's three images (docs/images/hero.png, screens.png, and
// devices.png) from a running dev build: it screenshots the app on a phone, a
// tablet, Windows, and the watch Tile's preview, then lays the shots out in
// device frames.
//
//   npm run dev:voucher                      in one terminal (sample data, no Ledger)
//   node dev/readme-images.mjs               in another
//   node dev/readme-images.mjs --url=http://localhost:1450 --out=docs/images
//
// A browser build without VITE_LEDGER_PROXY answers from the sample Ledger, so
// the images never hold anyone's real data. Redraw them after a UI change
// that shows on Today, Trends, Rules, the tray, a blocked screen, or the watch Tile.
import { chromium } from "playwright";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DEVICES } from "./shoot.mjs";

const args = Object.fromEntries(process.argv.slice(2).map((a) => { const [k, ...v] = a.replace(/^--/, "").split("="); return [k, v.join("=")]; }));
const url = (args.url ?? "http://localhost:1420").replace(/\/$/, "");
const out = path.resolve(args.out ?? path.join(import.meta.dirname, "..", "docs", "images"));
const root = path.join(import.meta.dirname, "..");
mkdirSync(out, { recursive: true });

// The app's own fonts and colors, so the captions match the screens.
const font = (pkg, file) => readFileSync(path.join(root, "node_modules", "@fontsource", pkg, "files", file)).toString("base64");
const FONTS = [
  ["Space Grotesk", 400, font("space-grotesk", "space-grotesk-latin-400-normal.woff2")],
  ["Space Grotesk", 500, font("space-grotesk", "space-grotesk-latin-500-normal.woff2")],
  ["Space Grotesk", 700, font("space-grotesk", "space-grotesk-latin-700-normal.woff2")],
  ["JetBrains Mono", 500, font("jetbrains-mono", "jetbrains-mono-latin-500-normal.woff2")],
  ["JetBrains Mono", 700, font("jetbrains-mono", "jetbrains-mono-latin-700-normal.woff2")],
].map(([family, weight, data]) => `@font-face { font-family: "${family}"; font-weight: ${weight}; src: url(data:font/woff2;base64,${data}) format("woff2"); }`).join("\n");
const theme = readFileSync(path.join(root, "packages", "core", "src", "theme.css"), "utf8");
const token = (name) => theme.match(new RegExp(`--${name}:\\s*(#[0-9a-f]{6})`, "i"))[1];
const C = { ground: token("ground"), surface: token("surface"), line: token("line"), muted: token("muted"), faint: token("faint"), ink: token("ink"), voucher: token("voucher") };
const MARK = `<svg viewBox="0 0 24 22" aria-hidden="true"><path d="M3 8a2 2 0 0 0 0 4v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4a2 2 0 0 0 0-4V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2z" fill="${C.voucher}"/><path d="M8.2 7.6l3.8 6.8 3.8-6.8" fill="none" stroke="${C.ground}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>`;

// --- Screenshots -----------------------------------------------------------

const browser = await chromium.launch();
const shots = {};
// A `then` may return a locator, to shoot that element instead of the page.
async function shoot(name, device, scale, pages) {
  const d = typeof device === "string" ? DEVICES[device] : device;
  const context = await browser.newContext({
    viewport: { width: d.width, height: d.height }, deviceScaleFactor: scale,
    isMobile: d.mobile, hasTouch: true, reducedMotion: "reduce",
  });
  const page = await context.newPage();
  for (const [key, route, then] of pages) {
    await page.goto(url + route, { waitUntil: "networkidle" });
    await page.waitForTimeout(500);
    const part = then ? await then(page) : null;
    if (then) await page.waitForTimeout(700);
    shots[`${name}-${key}`] = `data:image/png;base64,${(await (part ?? page).screenshot()).toString("base64")}`;
    console.log(`shot  ${name}-${key}`);
  }
  await context.close();
}
// The phone's Trends pages are picked from the tab bar's page numbers.
const trendsPage = (n) => async (page) => { await page.getByRole("tab", { name: `Page ${n}`, exact: true }).click(); };

try {
  await shoot("phone", "phone", 3, [
    ["today", "/"],
    ["insights", "/trends", trendsPage(1)],
    ["activity", "/trends", trendsPage(2)],
    // Distraction time's All apps tab: every app's hours on every device.
    ["allapps", "/trends", async (page) => { await trendsPage(2)(page); await page.getByText("All apps", { exact: true }).first().click(); }],
    ["log", "/trends", trendsPage(4)],
    ["rules", "/rules"],
    ["blocked", "/blocked?pkg=com.instagram.android&label=Instagram"],
    // The watch Tile, as Rules, Extras, Wallpaper and watch previews it.
    ["watch", "/rules/preview", async (page) => page.locator(".watch")],
  ]);
  await shoot("tab", "tab", 1.5, [["today", "/"]]);
  // The Windows tray pop-up and blocked window, at the sizes desktop.rs opens them.
  await shoot("win", { width: 380, height: 480, mobile: false }, 2.5, [["tray", "/tray"]]);
  await shoot("win", { width: 440, height: 460, mobile: false }, 2.5, [["blocked", "/pc-blocked?label=Steam&path=steam.exe"]]);

  // --- Layouts -------------------------------------------------------------

  const base = `${FONTS}
    * { box-sizing: border-box; }
    html, body { margin: 0; background: ${C.ground}; color: ${C.ink}; font-family: "Space Grotesk", sans-serif; }
    body { width: var(--w); height: var(--h); overflow: hidden; position: relative;
      background: radial-gradient(1200px 700px at 75% 40%, #16191d, ${C.ground} 70%); }
    .phone { position: absolute; padding: 12px; border-radius: 52px; background: #1b1d21;
      box-shadow: inset 0 0 0 2px #2c3036, 0 40px 80px rgba(0,0,0,.55); }
    .phone .screen { position: relative; border-radius: 40px; overflow: hidden; background: ${C.ground}; }
    .phone .screen::before { content: ""; position: absolute; z-index: 1; top: 12px; left: 50%; width: 14px; height: 14px; margin-left: -7px; border-radius: 50%; background: #050506; }
    .phone .bar { height: 36px; background: ${C.ground}; }
    .phone img { display: block; width: 400px; }
    .cap { font: 700 34px/1.2 "Space Grotesk"; color: ${C.muted}; letter-spacing: -.01em; }
    .mono { font-family: "JetBrains Mono", monospace; }`;

  // A phone at CSS width 400, scaled; the 36 px bar above the shot leaves room for the camera.
  const phone = (shot, style) => `<div class="phone" style="${style}"><div class="screen"><div class="bar"></div><img src="${shots[shot]}"></div></div>`;

  async function render(file, width, height, css, body) {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1.2 });
    const page = await context.newPage();
    await page.setContent(`<!doctype html><html><head><style>:root { --w: ${width}px; --h: ${height}px; } ${base} ${css}</style></head><body>${body}</body></html>`);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(200);
    writeFileSync(path.join(out, file), await page.screenshot());
    console.log(`wrote ${path.relative(process.cwd(), path.join(out, file))}`);
    await context.close();
  }

  // hero.png: the pitch on the left, three phones on the right.
  await render("hero.png", 2000, 1050, `
    .pitch { position: absolute; left: 100px; top: 0; bottom: 0; width: 700px; display: flex; flex-direction: column; justify-content: center; }
    .brand { display: flex; align-items: center; gap: 18px; font: 700 34px "JetBrains Mono"; letter-spacing: .3em; }
    .brand svg { width: 50px; height: 46px; }
    h1 { margin: 44px 0 30px; font: 700 112px/1 "Space Grotesk"; letter-spacing: -.035em; }
    h1 em { font-style: normal; color: ${C.voucher}; }
    .lede { margin: 0 0 40px; font-size: 30px; line-height: 1.38; color: ${C.muted}; }
    ol { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 22px; }
    li { display: flex; gap: 18px; font-size: 26px; line-height: 1.3; }
    li b { font: 700 24px/1.35 "JetBrains Mono"; color: ${C.voucher}; }
    .stage { position: absolute; inset: 0; perspective: 2400px; }`,
    `<div class="pitch">
      <div class="brand">${MARK}<span>VOUCHER</span></div>
      <h1>Screen time<br>you <em>earn</em>.</h1>
      <p class="lede">An app and site blocker for Android and Windows where free time is earned by real work, not granted on request.</p>
      <ol>
        <li><b>01</b><span>Finished tasks, workouts, steps, and focused time earn Vouchers</span></li>
        <li><b>02</b><span>Tear one off to open every Distraction for 10 minutes</span></li>
        <li><b>03</b><span>Loosening a rule waits until morning; Curfew keeps nights for sleep</span></li>
      </ol>
    </div>
    <div class="stage">
      ${phone("phone-log", "left: 860px; top: 120px; transform: scale(.88) rotateY(24deg) rotateZ(-4deg); transform-origin: right center; filter: brightness(.8);")}
      ${phone("phone-activity", "left: 1490px; top: 120px; transform: scale(.88) rotateY(-24deg) rotateZ(4deg); transform-origin: left center; filter: brightness(.8);")}
      ${phone("phone-today", "left: 1180px; top: 70px; transform: scale(1.0);")}
    </div>`);

  // screens.png: five phones in a row with captions.
  const row = [["phone-today", "Today"], ["phone-insights", "Trends"], ["phone-allapps", "All apps"], ["phone-rules", "Rules"], ["phone-blocked", "A paused app"]];
  await render("screens.png", 2000, 920, `
    body { background: ${C.ground}; }
    .row { position: absolute; inset: 36px 0 0; display: flex; justify-content: center; gap: 30px; }
    .slot { width: 366px; display: flex; flex-direction: column; align-items: center; }
    .slot .frame { position: relative; width: 366px; height: 794px; }
    .slot .phone { left: 0; top: 0; transform: scale(.856); transform-origin: top left; box-shadow: inset 0 0 0 2px #2c3036; }
    .slot .cap { margin-top: 26px; }`,
    `<div class="row">${row.map(([s, label]) => `<div class="slot"><div class="frame">${phone(s, "")}</div><div class="cap">${label}</div></div>`).join("")}</div>`);

  // devices.png: the tablet, the Windows tray pop-up, a paused program on Windows, and the watch Tile.
  await render("devices.png", 2000, 900, `
    body { background: ${C.ground}; }
    .col { position: absolute; top: 50px; }
    .col .cap { margin: 0 0 28px 6px; }
    .tablet { padding: 18px; border-radius: 40px; background: #1b1d21; box-shadow: inset 0 0 0 2px #2c3036; }
    .tablet img { display: block; width: 1100px; border-radius: 24px; }
    .win { border-radius: 10px; overflow: hidden; border: 1px solid #3a3f45; box-shadow: 0 30px 60px rgba(0,0,0,.55); background: ${C.ground}; }
    .win img { display: block; }
    .title { height: 34px; display: flex; align-items: center; padding: 0 14px; gap: 10px; background: #1b1d21; border-bottom: 1px solid ${C.line}; font-size: 14px; color: ${C.muted}; }
    .title svg { width: 16px; height: 15px; }
    .title i { margin-left: auto; font-style: normal; letter-spacing: 18px; color: ${C.faint}; }
    .watch { display: block; width: 250px; }`,
    `<div class="col" style="left: 50px"><div class="cap">Tablet: Today and Trends side by side</div>
      <div class="tablet"><img src="${shots["tab-today"]}"></div></div>
    <div class="col" style="left: 1226px"><div class="cap">Windows tray</div>
      <div class="win"><img src="${shots["win-tray"]}" style="width: 320px"></div></div>
    <div class="col" style="left: 1580px"><div class="cap">A paused program</div>
      <div class="win"><div class="title">${MARK}<span>Voucher</span><i>✕</i></div><img src="${shots["win-blocked"]}" style="width: 370px"></div></div>
    <div class="col" style="left: 1226px; top: 560px"><div class="cap">Galaxy Watch Tile</div>
      <img class="watch" src="${shots["phone-watch"]}"></div>`);
} finally {
  await browser.close();
}
