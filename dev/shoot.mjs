#!/usr/bin/env node
// Screenshots of a running dev build at a tablet's, a phone's, and a laptop's sizes, so a UI
// change can be shown (and checked) the same way every time. Sizes are CSS
// pixels: each device's resolution divided by its pixel density.
//
//   node dev/shoot.mjs                       every device, every page
//   node dev/shoot.mjs --only=tab,phone      some devices
//   node dev/shoot.mjs --pages=/trends       some pages
//   node dev/shoot.mjs --url=http://<lan-ip>:1420 --out=dev/shots
//
// A browser build without VITE_LEDGER_PROXY answers from the sample Ledger,
// so this needs no test Ledger. It also warns when a page scrolls sideways, and
// lists text cut off with an ellipsis: fine for a long name, never for a time or
// a sentence.
// First run: `npx playwright install chromium-headless-shell`.
import { chromium } from "playwright";
import { mkdirSync, realpathSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// Windows' maximized and snapped heights leave out the taskbar (48) and the
// title bar (about 30) at 125%; check them on a real laptop.
export const DEVICES = {
  // Tab S10 Ultra: 2960 x 1848 at 1.75.
  tab: { width: 1691, height: 1056, dpr: 1.75, mobile: true },
  "tab-portrait": { width: 1056, height: 1691, dpr: 1.75, mobile: true },
  // S24 Ultra: 1440 x 3120. Its CSS width follows Samsung's Screen zoom: 400 at
  // 3.6, 384 at 3.75 (the smallest default, so the tightest fit).
  phone: { width: 400, height: 867, dpr: 3.6, mobile: true },
  "phone-384": { width: 384, height: 832, dpr: 3.75, mobile: true },
  // Galaxy Book laptop: 1920 x 1080 at 125% is a 1536 x 864 screen. The window opens at
  // 1280 x 800 and can shrink to 390 x 600 (tauri.conf.json).
  win: { width: 1280, height: 800, dpr: 1.25, mobile: false },
  "win-max": { width: 1536, height: 786, dpr: 1.25, mobile: false },
  "win-half": { width: 768, height: 786, dpr: 1.25, mobile: false },
  "win-min": { width: 390, height: 600, dpr: 1.25, mobile: false },
};

/** Runs in the page: the text on screen that ends in an ellipsis. */
function cutOff() {
  const cut = [...document.querySelectorAll("body *")].filter((el) => {
    const { textOverflow, webkitLineClamp } = getComputedStyle(el);
    const short = (textOverflow === "ellipsis" && el.scrollWidth > el.clientWidth) || (webkitLineClamp !== "none" && el.scrollHeight > el.clientHeight + 1);
    return short && el.clientWidth > 0 && el.checkVisibility({ visibilityProperty: true, opacityProperty: true });
  });
  return [...new Set(cut.map((el) => el.textContent.trim().replace(/\s+/g, " ")).filter(Boolean))];
}

// Only when run, not when readme-images.mjs imports DEVICES.
if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = Object.fromEntries(process.argv.slice(2).map((a) => { const [k, ...v] = a.replace(/^--/, "").split("="); return [k, v.join("=")]; }));
  const url = (args.url ?? process.env.SHOOT_URL ?? "http://localhost:1420").replace(/\/$/, "");
  const out = path.resolve(args.out ?? path.join(import.meta.dirname, "shots"));
  const only = args.only ? args.only.split(",") : Object.keys(DEVICES);
  const pages = args.pages ? args.pages.split(",") : ["/", "/trends", "/rules"];

  const unknown = only.filter((d) => !DEVICES[d]);
  if (unknown.length) throw new Error(`No device ${unknown.join(", ")}; known: ${Object.keys(DEVICES).join(", ")}`);
  mkdirSync(out, { recursive: true });

  const browser = await chromium.launch();
  let wide = 0;
  try {
    for (const name of only) {
      const d = DEVICES[name];
      const context = await browser.newContext({
        viewport: { width: d.width, height: d.height },
        deviceScaleFactor: d.dpr,
        isMobile: d.mobile,
        hasTouch: true, // the laptop has a touchscreen too
        reducedMotion: "reduce",
      });
      const page = await context.newPage();
      for (const p of pages) {
        await page.goto(url + p, { waitUntil: "networkidle" });
        await page.waitForTimeout(400);
        const [route, query] = p.split("?");
        const slug = (route === "/" ? "-today" : route.replaceAll("/", "-")) + (query ? "-" + query.replace(/[^\w]+/g, "-") : "");
        const file = path.join(out, `${name}${slug}.png`);
        await page.screenshot({ path: file });
        const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
        if (over > 0) { wide++; console.log(`WIDE  ${name} ${p}: scrolls ${over}px sideways`); }
        for (const text of await page.evaluate(cutOff)) console.log(`CUT   ${name} ${p}: ${text}`);
        console.log(`shot  ${path.relative(process.cwd(), file)}`);
      }
      await context.close();
    }
  } finally {
    await browser.close();
  }
  process.exitCode = wide ? 1 : 0;
}
