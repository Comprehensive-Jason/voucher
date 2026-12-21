#!/usr/bin/env node
// Checks the UI rules in AGENTS.md that plain text can prove, across both
// apps and core (apps/*/src and packages/core/src):
//   color   No raw colors (hex, rgb(), hsl()) outside theme.css. The source
//           palette (palette.ts) and sample data (sample*.ts) are exempt,
//           and so are mask images, which only use a color's alpha.
//   press   A tappable thing (button, a link, role="button" or "tab",
//           anything with onclick or cursor: pointer, or a class used on one) that sets its own transition keeps
//           var(--press) in it, or its press spring snaps back.
//   motion  Timing and easing come from motion.ts: no literal durations,
//           delays, or easing curves in CSS transitions and animations, no
//           literal durations in script, svelte/easing only in motion.ts,
//           and every built-in Svelte transition passes its duration. Plain
//           "ease" is allowed: it is CSS's default, the same as writing none.
//   dash    No em dashes in UI text (or anywhere in these sources).
//   token   Every var(--name) without a fallback names a custom property
//           set somewhere in these sources (theme.css, a component, a
//           style attribute, or setProperty), so a renamed or deleted
//           token can't leave a color or size silently unset.
//   insights  The row sentences in insights/text.ts (the templates that
//           return Run[]) never say how sure, how big, or before and after:
//           no confidence words, no percentages, no "rose", "fell", or
//           "from X to Y".
// A line that must break a rule says why: a comment containing
// "ui-lint-allow <rule>: <reason>" on that line or the one above it.
// Run by core's `npm run check`. Exits 1 and lists every finding.
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const repo = path.join(import.meta.dirname, "..");
const ROOTS = ["apps/voucher/src", "apps/counterfoil/src", "packages/core/src"];


const files = [];
for (const root of ROOTS) {
  (function walk(dir) {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (/\.(ts|js|svelte|css|html)$/.test(e.name)) files.push(p);
    }
  })(path.join(repo, root));
}

// Custom properties set anywhere: "--name:" in CSS or a style string,
// style:--name, setProperty("--name"), or a "--name" key in script. A name
// built from a template ("--t-${k}") counts as a prefix.
const setTokens = new Set();
const setPrefixes = [];
for (const f of files) {
  const t = readFileSync(f, "utf8");
  for (const m of t.matchAll(/(?:^|[\s;{"'`(,])--([\w-]*)(\$\{[^}]*\}[\w-]*)?\s*:/gm)) (m[2] ? setPrefixes.push(m[1]) : setTokens.add(m[1]));
  for (const m of t.matchAll(/style:--([\w-]+)/g)) setTokens.add(m[1]);
  for (const m of t.matchAll(/setProperty\(\s*[`"']--([\w-]*)(\$\{)?/g)) (m[2] ? setPrefixes.push(m[1]) : setTokens.add(m[1]));
  for (const m of t.matchAll(/["'`]--([\w-]+)["'`]\s*[,\]:]/g)) setTokens.add(m[1]);
}
const tokenSet = (name) => setTokens.has(name) || setPrefixes.some((p) => p && name.startsWith(p));

const findings = [];
let lines = [];
let where = "";
const lineAt = (text, i) => text.slice(0, i).split("\n").length;
const allowed = (line, rule) => [line, line - 1].some((n) => lines[n - 1]?.includes(`ui-lint-allow ${rule}`));
function report(line, rule, message) {
  if (!allowed(line, rule)) findings.push(`${where}:${line} ${rule}: ${message}`);
}

/** Blanks out a span, keeping its newlines, so offsets and line numbers still match. */
const blank = (s) => s.replace(/[^\n]/g, " ");
const stripComments = (s) =>
  s.replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/(^|[^:"'`\\/])(\/\/[^\n]*)/g, (_, a, b) => a + blank(b));

/** The style regions of a file: the whole of a .css file, each <style> block of a .svelte or .html one. */
function styleRegions(file, text) {
  if (file.endsWith(".css")) return [{ start: 0, css: text }];
  if (!/\.(svelte|html)$/.test(file)) return [];
  return [...text.matchAll(/(<style[^>]*>)([\s\S]*?)<\/style>/g)].map((m) => ({ start: m.index + m[1].length, css: m[2] }));
}

/** Each innermost CSS rule: its selector, its declarations, and where each sits. */
function* cssRules(css) {
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selector = m[1].trim();
    const bodyStart = m.index + m[1].length + 1;
    let at = 0;
    for (const raw of m[2].split(";")) {
      const colon = raw.indexOf(":");
      if (colon > 0 && raw.trim()) {
        const lead = raw.length - raw.trimStart().length;
        yield { selector, body: m[2], prop: raw.slice(0, colon).trim().toLowerCase(), value: raw.slice(colon + 1).trim(), offset: bodyStart + at + lead };
      }
      at += raw.length + 1;
    }
  }
}

const HEX = /(?<![\w&{/#-])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})\b/g;
const FUNC_COLOR = /\b(?:rgba?|hsla?)\(\s*\d/g;
const colorExempt = (file) => /[\\/](theme\.css|palette\.ts|sample[^\\/]*\.ts)$/.test(file);

// The class names used on tappable elements, in each Svelte file and across all of them.
const TAPPABLE_TAG = /<(?:button\b|a\b[^>]*\bhref|[a-z][\w-]*\b[^>]*\b(?:role="(?:button|tab)"|onclick=|on:click))[^>]*>/g;
function tappableClasses(markup) {
  const out = new Set();
  for (const m of markup.matchAll(TAPPABLE_TAG)) {
    const tag = m[0];
    for (const c of tag.matchAll(/\bclass="([^"]*)"/g)) for (const name of c[1].replace(/\{[^}]*\}/g, " ").split(/\s+/)) if (name) out.add(name);
    for (const c of tag.matchAll(/\bclass:([\w-]+)/g)) out.add(c[1]);
  }
  return out;
}

/** Whether a selector's subject (its last compound) is a tappable element. */
function tappable(selector, classes) {
  return selector.split(",").some((one) => {
    const subject = one.replace(/:global\(([^)]*)\)/g, "$1").trim().split(/\s+|>|\+|~/).filter(Boolean).pop() ?? "";
    const bare = subject.replace(/::?[\w-]+(\([^)]*\))?/g, "");
    if (/^(button|a)\b/.test(bare) || /\[role=["']?(button|tab)/.test(bare)) return true;
    return [...bare.matchAll(/\.([\w-]+)/g)].some((c) => classes.has(c[1]));
  });
}

const TIME = /(?<![\w.-])(\d*\.?\d+)(ms|s)\b/g;
const EASING = /(?<![\w-])(ease-in-out|ease-in|ease-out|linear|step-start|step-end)(?![\w(-])|\b(cubic-bezier|steps|linear)\(/;

const texts = new Map(files.map((f) => [f, readFileSync(f, "utf8")]));
const allTappable = new Set();
for (const [f, t] of texts) if (f.endsWith(".svelte")) for (const c of tappableClasses(stripComments(t))) allTappable.add(c);

for (const [file, text] of texts) {
  where = path.relative(repo, file).split(path.sep).join("/");
  lines = text.split("\n");
  const isMotion = where === "packages/core/src/motion.ts";
  const regions = styleRegions(file, text);

  // dash: anywhere, comments included.
  for (const m of text.matchAll(/—|&mdash;|\\u2014/g)) report(lineAt(text, m.index), "dash", "an em dash; use a comma, colon, parentheses, or a new sentence");

  // Style: color, press, motion.
  const localTappable = file.endsWith(".svelte") ? tappableClasses(stripComments(text)) : allTappable;
  for (const { start, css } of regions) {
    const clean = stripComments(css);
    for (const d of cssRules(clean)) {
      const line = lineAt(text, start + d.offset);
      if (!colorExempt(file) && !/^(-webkit-)?mask/.test(d.prop)) {
        for (const m of d.value.matchAll(HEX)) report(line, "color", `${m[0]} in ${d.prop}; use a token from theme.css`);
        for (const m of d.value.matchAll(FUNC_COLOR)) report(line, "color", `${m[0]}...) in ${d.prop}; use a token from theme.css`);
      }
      if ((d.prop === "transition" || d.prop === "transition-property") && d.value !== "none" && !d.value.includes("var(--press)") && (/cursor:\s*pointer/.test(d.body) || tappable(d.selector, localTappable)))
        report(line, "press", `"${d.selector}" is tappable and sets its own ${d.prop} without var(--press)`);
      if (!isMotion && /^(transition|animation)(-duration|-delay|-timing-function)?$/.test(d.prop)) {
        const value = d.value.replace(/var\([^)]*\)/g, "");
        for (const m of value.matchAll(TIME)) if (Number(m[1]) !== 0) report(line, "motion", `${m[0]} in ${d.prop}; use a --t-* variable from motion.ts`);
        const e = value.match(EASING);
        if (e) report(line, "motion", `${e[0]} in ${d.prop}; use var(--ease-out) or var(--ease-in) from motion.ts`);
      }
    }
  }

  // Everything outside style blocks, without comments.
  let rest = text;
  for (const { start, css } of regions) rest = rest.slice(0, start) + blank(css) + rest.slice(start + css.length);
  if (regions.length && file.endsWith(".css")) rest = "";
  rest = stripComments(rest);
  if (!colorExempt(file)) {
    for (const m of rest.matchAll(HEX)) report(lineAt(rest, m.index), "color", `${m[0]}; use a token from theme.css`);
    for (const m of rest.matchAll(FUNC_COLOR)) report(lineAt(rest, m.index), "color", `${m[0]}...); use a token from theme.css`);
  }
  if (!isMotion) {
    for (const m of rest.matchAll(/\b(duration|delay)\s*:\s*[1-9][\d_]*(?![\w.(])/g)) report(lineAt(rest, m.index), "motion", `${m[0]}; use ms() or MOTION from motion.ts`);
    for (const m of rest.matchAll(/from\s*["']svelte\/easing["']/g)) report(lineAt(rest, m.index), "motion", "svelte/easing; use easeOut, easeIn, or EASE from motion.ts");
    if (file.endsWith(".svelte")) {
      const builtins = new Set();
      for (const m of rest.matchAll(/import\s*\{([^}]*)\}\s*from\s*["']svelte\/(?:transition|animate)["']/g))
        for (const name of m[1].split(",")) { const local = name.trim().split(/\s+as\s+/).pop(); if (local) builtins.add(local); }
      for (const m of rest.matchAll(/\b(?:transition|in|out|animate):([\w]+)(?:\|[\w]+)*(=\{\{[\s\S]*?\}\})?/g))
        if (builtins.has(m[1]) && !/\bduration\b/.test(m[2] ?? "")) report(lineAt(rest, m.index), "motion", `${m[1]} without a duration falls back to Svelte's own; pass ms() from motion.ts`);
    }
  }

  // token: var(--name) with no fallback names something set somewhere.
  for (const m of stripComments(text).matchAll(/var\(\s*--([\w-]+)\s*\)/g))
    if (!tokenSet(m[1])) report(lineAt(text, m.index), "token", `--${m[1]} is set nowhere; use a token from theme.css`);

  // insights: the row sentences.
  if (where === "packages/core/src/insights/text.ts") {
    const CONFIDENCE = /\b(sure|surely|likely|unlikely|probably|probable|confident|confidence|certain|certainly|significant|significance|chance|odds|maybe|perhaps|definitely|clearly)\b/i;
    const SIZE = /%|\b(rose|fell|doubled|halved|times as|more than|less than|up by|down by)\b|\bfrom \$\{[^}]*\} to \$\{/i;
    const code = stripComments(text);
    // Top-level declarations, each from its first line to the next one's.
    const starts = [...code.matchAll(/^(?:export\s+)?(?:function|const)\s+\w+/gm)].map((m) => m.index);
    starts.forEach((s, i) => {
      const decl = code.slice(s, starts[i + 1] ?? code.length);
      if (!/\)\s*:\s*Run\[\]/.test(decl.slice(0, decl.indexOf("{") > 0 ? Math.max(decl.indexOf("=>"), decl.indexOf("{")) + 2 : undefined))) return;
      for (const lit of decl.matchAll(/`(?:[^`\\]|\\.)*`|"(?:[^"\\]|\\.)*"/g)) {
        const words = lit[0];
        const bad = words.match(CONFIDENCE) ?? words.match(SIZE);
        if (bad) report(lineAt(code, s + lit.index), "insights", `"${bad[0]}" in a row sentence; the picture, pill, and bars say how sure and how much`);
      }
    });
  }
}

if (findings.length) {
  console.error(`UI rules broken (see AGENTS.md, UI conventions):\n  ${findings.join("\n  ")}`);
  process.exit(1);
}
console.log(`UI rules: ${files.length} files checked, no raw colors, unset tokens, snapping presses, stray timings, em dashes, or numbers in Insights sentences.`);
