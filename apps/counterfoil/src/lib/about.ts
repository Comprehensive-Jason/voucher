// What each of Counterfoil's cards is for and how to read it, shown inside
// the card while arranging. One entry per panel in lib/cards.ts' PANELS; the
// hues and the {hue:words} markup are in $core/about.ts, and how they're
// written is in Voucher's lib/about.ts.
import type { PanelId } from "./cards";
import { defineAbout } from "$core/about";

export const ABOUT = defineAbout<PanelId>()({
  insights: {
    for: "What my history turned up, the biggest and surest first.",
    read: [
      "Each row is one finding. Three show; scroll under \"N more\" for the rest.",
      "The same kinds as Voucher's Insights, plus goals: each goal's hit rate over the last 4 weeks, and goals that go together or pull against each other.",
      "The sentence says what was found, with sources and blocklists in {sources:their own colors}. The pill is the change: {green:green} when better, {crimson:crimson} when worse, and {gold:gold} for a record.",
      "The bars say how sure: 1 bar Low, 2 Medium, 3 High. Records and lapses are plain counts, so they have none. Tap a row for what it rests on.",
      "Findings hidden in Voucher stay hidden here. Experiments are started and run from Voucher.",
    ],
  },
  goals: {
    for: "How each of my goals is going.",
    read: [
      "A row per goal, the Daily goal first. Under the name is what it asks: at least or at most, per Day or per week (Monday to Sunday).",
      "The strip is the last 4 weeks of Days, or 12 weeks for a weekly goal: {gold:gold} met, hollow missed, {gray:hatched} nothing recorded, and dashed still going. An \"at least\" goal is met the moment it's reached.",
      "Streak is how many Days or weeks in a row it's been met. A hatched one counts neither way.",
      "4 wk and 12 wk are the share met, as {gold:gold bars}, leaving out unknowns. The past is judged against today's target, except the Daily goal, which uses each Day's own.",
      "Tap a row to change or remove its goal, or + to add one.",
      "Changing the Daily goal is a rule change: it starts with the next Day (a lower one waits for 06:00) and leaves a {marker:rule Marker}. Other goals just save.",
      "Counterfoil doesn't read your health app's sleep target. Set a matching one here if you want the two to agree.",
    ],
  },
  sleep: {
    for: "How my nights go, and how the Day after each one went.",
    read: [
      "A row per night, newest at the bottom, from 20:00 to 12:00. A night belongs to the Day it wakes into. {night:Curfew's hours} are shaded.",
      "A {sleep:filled bar} is sleep Health Connect recorded. A {sleep:hollow dashed bar} is estimated from when your devices were last and first used. Hours asleep are at the row's end.",
      "The {gold:dashed gold lines} are your usual bedtime and wake-up over the last 4 weeks.",
      "Columns at the right show the Day after: your Curfew answer ({green:Yes}, {mostly:Mostly}, or {crimson:No}), Vouchers as a {green:green bar} with a {gold:gold tick} at the Daily goal, and Distraction in {sources:each blocklist's color}, hatched when no device reported. Pick them below.",
      "A 1/3 card fits two columns; a taller one fits all three.",
      "A {marker:flag} by a date marks a Marker. Tap a row to pick its Day for the other cards; the picked row is lit.",
    ],
  },
  calendar: {
    for: "Whether busy Days cost Vouchers.",
    read: [
      "A column per Day over 4 weeks. Calendar time rises above the middle line in {calendar:the calendar color}; Vouchers hang below it in {green:green}.",
      "Every timed event counts, since a calendar can't say which are meetings. All-day, declined, and free ones don't.",
      "The {gold:dashed gold line} is the Daily goal. {marker:Thin lines} mark Markers.",
      "The arrows step a week at a time. Tap a column to pick its Day for the other cards.",
      "Calendars are chosen in Voucher, under Rules, Sources.",
    ],
  },
  gooddays: {
    for: "When one thing happens, what else tends to go better or worse: that Day, the Day after, or the night after.",
    read: [
      "Each row compares Days with something to Days without it, like \"Anki Days\", \"Day after Workout\", or \"Night after Anki\". Rows are grouped by what changed.",
      "The pill is the change, {green:green} when better and {crimson:crimson} when worse. The split bar counts Days without (hollow) and with (filled).",
      "The bars say how likely the difference is real and not luck: 1 bar maybe, 2 probably, 3 very likely. Anything weaker is hidden.",
      "At 2/3 and Full height, every row sits on one scale: how many times bigger or smaller it is on Days with. ×1 is no change, and halving sits as far left as doubling sits right. Past ×8 or ×1/8, a row is pinned at the edge with a chevron.",
      "The something can be a source earning, {night:a good night} (asleep at least as long as on half your nights), a busy Day (among your busiest third for calendar time), or late Distraction (15 minutes or more after 22:00).",
      "What changes: each source's Vouchers, how often a blocked open ended in an Unlock, the Day's longest focus stretch, {gray:Distraction} minutes, and {sleep:time asleep}.",
      "Some pairs are never compared. {gray:Distraction} isn't compared with sources, since earning pays for Unlocks. Sleep is only compared with the Day before it, and late Distraction only with that night's sleep.",
      "\"Focus stretch length\" compares work stretches that had 10 minutes or more of {salmon:an Unlock} or Distraction in the hour before with ones that didn't.",
      "A finding needs at least 8 Days on each side and a change that stands out from the usual Day-to-Day swing. Days missing what's compared are left out, not counted as zero.",
      "To judge luck, it pairs one week's activities with another week's results thousands of times. Even so, up to 1 in 20 three-bar findings may be luck, 1 in 10 two-bar, and 1 in 5 one-bar.",
      "These are things that go together, not proof that one causes the other.",
    ],
  },
});
