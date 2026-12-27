// Voucher's keyboard shortcuts, for a PC or a keyboard attached to a tablet
// or phone. KEYS is the list the shortcuts sheet (Extras > Keyboard
// shortcuts, or ?) shows, and `onKey` is what the layout runs on every key:
// a key added to one goes in the other too. On Windows one more, off until turned on,
// opens Voucher from anywhere (`openShortcut`, kept by the Rust side).
import { goto } from "$app/navigation";
import { tick } from "svelte";
import { inTauri, RULES_CHANGED } from "$core/api";
import { PAGE_STRIP, turnPage } from "$core/pageturn";
import { flash } from "$core/toast.svelte";
import { tabBeside } from "$lib/components/RulesTabs.svelte";
import { device, onWindows } from "$lib/device";

/** Asks every screen showing the Ledger's answers to ask again now (Ctrl+R).
 *  Rules' panels already listen for RULES_CHANGED; Today listens for this. */
export const REFRESH = "voucher:refresh";

/** Whether the shortcuts sheet is open. */
export const shortcutsSheet = $state({ open: false });

/** One row of the sheet: the keys (each group of keys is one way to press
 *  it), what it does, and the layouts it's for. */
export type KeyRow = { keys: string[][]; what: string; only?: "wide" | "narrow" };
export const KEYS: { title: string; rows: KeyRow[] }[] = [
  { title: "Move around", rows: [
    { keys: [["Ctrl", "1"]], what: "Today" },
    { keys: [["Ctrl", "2"]], what: "Trends", only: "narrow" },
    { keys: [["Ctrl", "3"], ["Ctrl", ","]], what: "Rules" },
    { keys: [["Esc"]], what: "Back, out of an editor or Rules" },
    { keys: [["←"], ["→"]], what: "The page before or after", only: "wide" },
    { keys: [["←"], ["→"]], what: "Trends' pages, or Rules' tabs", only: "narrow" },
    { keys: [["?"]], what: "These shortcuts" },
  ] },
  { title: "Vouchers", rows: [
    { keys: [["T"]], what: "Pick up the top Voucher" },
    { keys: [["Enter"]], what: "Tear it off, once picked up" },
    { keys: [["+"], ["−"]], what: "One Voucher more or fewer to tear" },
    { keys: [["Ctrl", "R"], ["F5"]], what: "Ask the Ledger again now" },
  ] },
];

/** Typing in a field: plain keys are the field's. */
function typing(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  if (el.isContentEditable || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) return true;
  return el instanceof HTMLInputElement && !["checkbox", "radio", "button", "submit", "range"].includes(el.type);
}

/** Left and Right already mean something here: a slider, a set of choices,
 *  or a sideways scroller that isn't a strip of pages. */
function ownsArrows(el: Element | null): boolean {
  if (!el) return false;
  if (el.closest("[role=slider], [role=radiogroup], [role=tablist], [role=listbox], [role=menu], [role=grid]")) return true;
  for (let at: Element | null = el; at && at !== document.body; at = at.parentElement) {
    if (at.matches(PAGE_STRIP)) return false;
    if (at.scrollWidth > at.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(at).overflowX)) return true;
  }
  return false;
}

/** The back button of the page in front (not the dashboard under Rules). */
function backButton(): HTMLButtonElement | null {
  const shown = [...document.querySelectorAll<HTMLButtonElement>(".pagehead .back")].filter((b) => !b.closest("[inert], [aria-hidden=true]"));
  return shown.at(-1) ?? null;
}

/** Moves focus to the top Voucher (on Today), so Enter tears it and + and −
 *  set how many. Two keys on purpose: a stray key never spends one. */
async function pickUpVoucher() {
  if (location.pathname !== "/") await goto("/");
  await tick();
  const voucher = document.querySelector<HTMLElement>("[data-voucher]");
  if (!voucher) { flash("No Vouchers to tear right now."); return; }
  voucher.scrollIntoView({ block: "nearest" });
  voucher.focus({ focusVisible: true } as FocusOptions);
}

function refresh() {
  window.dispatchEvent(new Event(REFRESH));
  window.dispatchEvent(new Event(RULES_CHANGED));
}

/** Runs the shortcut for `e`, if it is one. `wide`: the dashboard layout. */
export function onKey(e: KeyboardEvent, wide: boolean) {
  if (e.defaultPrevented || e.isComposing) return;
  // A sheet open over the page has the keys (Escape closes it).
  if (document.querySelector("[aria-modal=true]")) return;
  const path = location.pathname;
  const done = () => e.preventDefault();
  const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;

  if (ctrl && (e.code === "Digit1" || e.code === "Numpad1")) { done(); goto("/"); return; }
  if (ctrl && (e.code === "Digit2" || e.code === "Numpad2")) { done(); goto(wide ? "/" : "/trends"); return; }
  if (ctrl && (e.code === "Digit3" || e.code === "Numpad3" || e.key === ",")) { done(); if (!path.startsWith("/rules")) goto("/rules"); return; }
  // Also keeps Ctrl+R and F5 from reloading the whole window.
  if ((ctrl && e.code === "KeyR") || (e.key === "F5" && !e.altKey)) { done(); refresh(); return; }

  if (e.ctrlKey || e.metaKey || e.altKey || typing(document.activeElement)) return;
  if (e.key === "Escape") {
    const back = backButton();
    if (back) { done(); back.click(); }
    return;
  }
  if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    if (ownsArrows(document.activeElement)) return;
    const way = e.key === "ArrowRight" ? 1 : -1;
    if (path === (wide ? "/" : "/trends")) { if (turnPage(way)) done(); return; }
    const tab = wide ? null : tabBeside(path, way);
    if (tab) { done(); goto(tab, { replaceState: true }); }
    return;
  }
  if (e.key === "t" || e.key === "T") { done(); pickUpVoucher(); return; }
  if (e.key === "?") { done(); shortcutsSheet.open = true; }
}

// ---- Open Voucher from anywhere (Windows) ----

/** The shortcut that opens Voucher from anywhere on the PC: keys as
 *  modifiers and a key code ("Ctrl+Alt+Shift+KeyV"), whether it's on, and
 *  why the saved one couldn't be set up when Voucher started. */
export type OpenShortcut = { keys: string; on: boolean; error: string | null };

/** Whether this device can have one: Windows, or a browser preview made to look like it. */
export const canOpenFromAnywhere = onWindows;

let sample: OpenShortcut = { keys: "Ctrl+Alt+Shift+KeyV", on: false, error: null };

export async function openShortcut(): Promise<OpenShortcut> {
  return inTauri ? device<OpenShortcut>("openShortcut") : { ...sample };
}

/** Turns it on or off with `keys`; a failure leaves it as it was. */
export async function setOpenShortcut(keys: string, on: boolean): Promise<OpenShortcut> {
  if (inTauri) return device<OpenShortcut>("setOpenShortcut", { keys, on });
  if (!/(^|\+)(Ctrl|Alt)\+/.test(keys)) throw new Error("Use Ctrl or Alt with it, so it doesn't take a key from other programs.");
  sample = { keys, on, error: null };
  return { ...sample };
}

const MODIFIERS = ["Control", "Alt", "Shift", "Meta", "AltGraph", "CapsLock", "NumLock", "Fn"];

/** The keys pressed in `e` as a shortcut ("Ctrl+Alt+Shift+KeyV"), or null
 *  while only modifiers are down. */
export function recorded(e: KeyboardEvent): string | null {
  if (MODIFIERS.includes(e.key) || !e.code) return null;
  const parts = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean) as string[];
  return [...parts, e.code].join("+");
}

/** A shortcut's keys as they're written on the keyboard: ["Ctrl", "Alt", "Shift", "V"]. */
export function keyLabels(keys: string): string[] {
  return keys.split("+").map((k) => k
    .replace(/^Key([A-Z])$/, "$1").replace(/^Digit(\d)$/, "$1").replace(/^Numpad(\d)$/, "Num $1")
    .replace(/^Arrow(Left|Right|Up|Down)$/, (_, d: string) => ({ Left: "←", Right: "→", Up: "↑", Down: "↓" })[d] ?? d)
    .replace(/^Comma$/, ",").replace(/^Period$/, ".").replace(/^Slash$/, "/").replace(/^Semicolon$/, ";")
    .replace(/^Quote$/, "'").replace(/^Backquote$/, "`").replace(/^Minus$/, "-").replace(/^Equal$/, "=")
    .replace(/^BracketLeft$/, "[").replace(/^BracketRight$/, "]").replace(/^Backslash$/, "\\"));
}
