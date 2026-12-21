// Dates and times for display. The Ledger sends moments in UTC; they are shown
// on the Ledger's clock (its time zone), in 24-hour time.

/** "2026-10-07" shifted by `days`. */
export function shiftDay(day: string, days: number): string {
  const d = new Date(`${day}T12:00:00Z`);
  d.setUTCDate(d.getUTCDate() + days);
  return d.toISOString().slice(0, 10);
}

/** One formatter per time zone: building one is slow (a fraction of a
 *  millisecond), and charts ask for hundreds of times at once. */
const clocks = new Map<string, Intl.DateTimeFormat>();

/** "15:20" for a moment, on `timeZone`'s clock. */
export function clock(at: string, timeZone: string): string {
  let format = clocks.get(timeZone);
  if (!format) clocks.set(timeZone, (format = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hourCycle: "h23", timeZone })));
  return format.format(new Date(at));
}

/** The hour (0 to 23) of a moment on `timeZone`'s clock. */
export function hourOf(at: string, timeZone: string): number {
  return Number(clock(at, timeZone).slice(0, 2));
}

const stamps = new Map<string, Intl.DateTimeFormat>();
function localStamp(at: string, timeZone: string) {
  let format = stamps.get(timeZone);
  if (!format) stamps.set(timeZone, (format = new Intl.DateTimeFormat("en-CA", { year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23", timeZone })));
  return Object.fromEntries(format.formatToParts(new Date(at)).map((x) => [x.type, x.value]));
}

/** The Ledger Day containing `at`. Curfew ends at `start` (HH:MM:SS) on its clock. */
export function dayOf(at: string, timeZone: string, start: string): string {
  const p = localStamp(at, timeZone);
  const date = `${p.year}-${p.month}-${p.day}`;
  return `${p.hour}:${p.minute}:${p.second}` < start ? shiftDay(date, -1) : date;
}

/** Minutes from 06:00 on `day` (the Day's start) to a moment, on
 *  `timeZone`'s clock: 0 to 1440 inside the Day, negative before it, past
 *  1440 after. */
export function minutesIntoDay(at: string, day: string, timeZone: string, start = 6): number {
  const p = localStamp(at, timeZone);
  const days = Math.round((Date.parse(`${p.year}-${p.month}-${p.day}T12:00:00Z`) - Date.parse(`${day}T12:00:00Z`)) / 86_400_000);
  return days * 1440 + Number(p.hour) * 60 + Number(p.minute) - start * 60;
}

/** A length of time as "7h12" (hours and minutes), as the sleep charts write it. */
export const hoursAndMinutes = (m: number) => { const r = Math.round(m); return `${Math.floor(r / 60)}h${String(r % 60).padStart(2, "0")}`; };

/** A date as "09-18", with the year only when it isn't this one ("2025-09-18"): the one date format on every screen. */
export function shortDate(day: string, today: string): string {
  return day.slice(0, 4) === today.slice(0, 4) ? day.slice(5) : day;
}

/** "Today", "Yesterday", "Two days ago", or the date with its weekday ("Fri 09-18"; the year only when it isn't this one). */
export function dayLabel(day: string, today: string): string {
  if (day === today) return "Today";
  if (day === shiftDay(today, -1)) return "Yesterday";
  if (day === shiftDay(today, -2)) return "Two Days ago";
  const weekday = WEEKDAYS[new Date(`${day}T12:00:00Z`).getUTCDay()];
  return `${weekday} ${shortDate(day, today)}`;
}

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const sameYear = (a: string, b: string) => a.slice(0, 4) === b.slice(0, 4);
const MONTH_NAMES = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** The Monday of `day`'s week. */
const mondayOf = (day: string) => shiftDay(day, -((new Date(`${day}T12:00:00Z`).getUTCDay() + 6) % 7));

/** What a date switcher shows for the Day, week, or month holding `day`:
 *  "Today", "This week", "Last week", "Week of 09-14", "This month", "Sep",
 *  "Sep 2025". The same words on every card. */
export function periodLabel(unit: "day" | "week" | "month" | "year", day: string, today: string): string {
  if (unit === "day") return dayLabel(day, today);
  if (unit === "year") {
    const y = Number(day.slice(0, 4)), ty = Number(today.slice(0, 4));
    return y === ty ? "This year" : y === ty - 1 ? "Last year" : String(y);
  }
  if (unit === "week") {
    const monday = mondayOf(day), now = mondayOf(today);
    if (monday === now) return "This week";
    if (monday === shiftDay(now, -7)) return "Last week";
    return `Week of ${sameYear(monday, today) ? monday.slice(5) : monday}`;
  }
  const [y, m] = day.split("-").map(Number), [ty, tm] = today.split("-").map(Number);
  if (y === ty && m === tm) return "This month";
  if (y * 12 + m === ty * 12 + tm - 1) return "Last month";
  return `${MONTH_NAMES[m - 1]}${y !== ty ? ` ${y}` : ""}`;
}

/** The same Day, week, or month in as few letters as it takes, for a date
 *  switcher with no room for `periodLabel`: "09-18", a week by its Monday
 *  ("09-14"), or "Sep". Today stays "Today". */
export function periodShort(unit: "day" | "week" | "month", day: string, today: string): string {
  if (unit === "month") return `${MONTH_NAMES[Number(day.slice(5, 7)) - 1]}${sameYear(day, today) ? "" : ` ${day.slice(0, 4)}`}`;
  return unit === "day" && day === today ? "Today" : shortDate(unit === "week" ? mondayOf(day) : day, today);
}

/** The most Days the Ledger's `/history` answers (HISTORY_DAYS_MAX in its lib.rs). */
export const HISTORY_DAYS_MAX = 1100;

/** Days to fetch so the history grid's week-columns start on a Monday and end
 *  with `today`: back to the week of `firstDay`, and never fewer than twelve
 *  weeks (or more than about three years). */
export function historyDays(today: string, firstDay?: string): number {
  const twelve = twelveWeeks(today);
  if (!firstDay || firstDay >= today) return twelve;
  const weekday = (new Date(`${firstDay}T12:00:00Z`).getUTCDay() + 6) % 7;
  const span = Math.round((Date.parse(`${today}T12:00:00Z`) - Date.parse(`${firstDay}T12:00:00Z`)) / 86_400_000);
  return Math.min(HISTORY_DAYS_MAX, Math.max(twelve, span + weekday + 1));
}

/** Days to fetch so twelve week-columns start on a Monday and end with `today`. */
export function twelveWeeks(today: string): number {
  const weekday = (new Date(`${today}T12:00:00Z`).getUTCDay() + 6) % 7;
  return 77 + weekday + 1;
}
