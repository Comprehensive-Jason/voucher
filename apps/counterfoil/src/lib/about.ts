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
      "Each row is one finding; the top one is raised. After three, the rest follow under \"N more\".",
      "Goal findings cover every goal here, not only work ones: a goal's hit rate over the last 4 weeks shifting from the 8 before, and goals that go together or pull against each other.",
      "The sentence says what was found, with sources and blocklists in {sources:their own colors}. The pill is the change, {green:green} when better and {crimson:red} when worse, or a new best in {gold:gold}.",
      "In the picture, hollow is without and filled is with, a {gray:dashed} line is the usual, and {crimson:red hours} are the ones the sentence names.",
      "The bars say how sure: 1 bar Low, 2 Medium, and 3 High. Records and lapses are plain counts, so they have none. Tap a row for the evidence: a bigger picture with labels, and the numbers behind it.",
      "Findings hidden in Voucher stay hidden here, and only Voucher can hide them. Experiments are started and run from Voucher.",
    ],
  },
  goals: {
    for: "How each of my goals is going.",
    read: [
      "A row per goal, the Daily goal first. Under the name is what it asks: at least or at most, per Day or per week (Monday to Sunday).",
      "The strip is the last 4 weeks of Days, or 12 weeks for a weekly goal: {gold:gold} met, hollow missed, {gray:hatched} too little recorded, and dashed still open.",
      "A total settles as soon as it's reached or passed. A weekly average waits for the week to end.",
      "Streak is how many Days or weeks in a row it's been met, up to now. A hatched one counts neither way.",
      "4 wk and 12 wk are the share met, as {gold:gold bars}, leaving out unknowns. The past is judged against today's target, except the Daily goal, which uses each Day's own.",
      "Tap a row to change its goal, or + to add one. Any goal but the Daily goal can be removed.",
      "Changing the Daily goal is a rule change: it starts with the next Day and leaves a rule Marker. Other goals save at once and change nothing else.",
      "Counterfoil doesn't read your health app's sleep target. Set a matching one here if you want the two to agree.",
    ],
  },
  sleep: {
    for: "How my nights go, and how the Day after each one went.",
    read: [
      "A row per night, newest at the bottom, from 20:00 to 12:00. A night belongs to the Day it wakes into. {night:Curfew's hours} are shaded.",
      "Each {sleep:bar} runs from bedtime to wake-up, as Health Connect recorded it; a night it has nothing for shows none. The number after it is time asleep.",
      "The {gold:dashed gold lines} are your usual bedtime and wake-up over the last 4 weeks.",
      "Columns at the right show the Day after. Pick them below: a 1/3 card fits two, a taller one all three.",
      "\"Day\" is your Curfew answer ({green:Yes}, {mostly:Mostly}, or {crimson:No}). \"Earned\" is Vouchers, a {green:green bar} with a {gold:gold tick} at the Daily goal. \"Distr\" is Distraction in {sources:each blocklist's color}, hatched when no device reported.",
      "A {marker:flag} by a date marks a Marker. Tap a row to pick its Day for the other cards; the picked row is lit.",
    ],
  },
  calendar: {
    for: "Whether busy Days cost Vouchers.",
    read: [
      "A column per Day over 4 weeks. Calendar time rises above the middle line in {calendar:the calendar color}; Vouchers hang below it in {green:green}.",
      "All-day, free, declined, and canceled events are left out. Any other timed event counts, since a calendar can't say which are meetings.",
      "The {gold:dashed gold line} is the Daily goal, with its number at the left. {marker:Thin lines} with a flag mark Markers.",
      "The arrows step a week at a time. Tap a column to pick its Day for the other cards.",
      "Calendars are chosen in Voucher, under Rules, Sources.",
    ],
  },
  gooddays: {
    for: "When one thing happens, what else tends to go better or worse: that Day, the Day after, or the night after.",
    read: [
      "Each finding compares Days with something to Days without it, like \"Anki Days\", \"Day after Workout\", or \"Night after Anki\". Findings are grouped by what changed.",
      "The something can be a source earning, {night:a good night} (asleep at least as long as on half your nights), a busy Day (among your busiest third for calendar time), or late Distraction (15 minutes or more after 22:00).",
      "What changes: each source's Vouchers, how often a blocked open ended in an Unlock, the Day's longest focus stretch, {gray:Distraction} minutes, and {sleep:time asleep}.",
      "The pill is the change, {green:green} when better and {crimson:red} when worse. The split bar counts Days without (hollow) and with (filled).",
      "The bars say how sure it is that the difference isn't luck: 1 bar Low, 2 Medium, and 3 High. Anything less sure is hidden.",
      "On a big enough card, findings share one scale. Each hollow dot sits at ×1, Days without; the filled dot is Days with, so ×2 is twice as much and ×1/2 half. Past ×8 or ×1/8 it's pinned at the edge with a chevron.",
      "Some pairs are never compared. {gray:Distraction} only meets a good night and busy Days, never a source, since earning pays for Unlocks. Time asleep is only compared with the Day before it, a good night only with the Day it wakes into, and late Distraction only with that night's sleep.",
      "\"Focus stretch length\" compares work stretches, not Days: ones with 10 minutes or more of {salmon:an Unlock} or Distraction in the hour before against ones without.",
      "A finding needs at least 8 Days on each side (8 stretches for Focus stretch length) and a change that stands out from the usual swing. Days missing what's compared are left out, not counted as zero.",
      "It checks for luck by shuffling whole weeks thousands of times. Among 3-bar findings, up to 1 in 20 may still be luck; among those with 2 or more bars, 1 in 10; among all, 1 in 5.",
      "These are things that go together, not proof that one causes the other.",
    ],
  },
});
