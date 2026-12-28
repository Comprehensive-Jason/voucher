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
      "Each row is one finding, and the top one sits raised. After the first three, the rest follow under \"N more\".",
      "Goal findings cover all your goals; Voucher shows only the ones about work. They compare how often you met a goal in the last 4 weeks with the 8 before, and say when meeting one goal goes with meeting or missing another.",
      "The sentence says what was found, with sources and blocklists in {sources:their own colors}. The pill is the number found: {green:green} when better and {crimson:red} when worse.",
      "The picture matches the finding: dots for Days without (hollow) and with (filled), a line of recent Days over the usual ({gray:dashed}), an arrow from before a Marker to after it, the Day's hours with the ones named in {crimson:red}, recent Days as squares, or a goal's weeks as bars, with the last 4 in color.",
      "The bars say how sure: 1 bar Low, 2 Medium, and 3 High. A run of missed goal Days is a plain count, so it has none.",
      "Tap a row for the evidence: a bigger picture with labels, and the numbers behind it.",
      "This card only shows findings. To hide one, or to try out a rule change for about two weeks (an Experiment), use the Insights card in the Voucher app. A finding you hide there is hidden here too, until it changes a lot.",
    ],
  },
  goals: {
    for: "How each of my goals is going.",
    read: [
      "A row per goal, the Daily goal first, with what it asks under its name. Weeks run Monday to Sunday.",
      "The strip is the last 4 weeks of Days and today, or the last 12 weeks and this week for a weekly goal: {gold:gold} met, hollow missed, {gray:hatched} too little recorded (for a week, under 4 Days), and dashed still going.",
      "An \"at least\" goal is met as soon as you reach it, and an \"at most\" goal is missed as soon as you go over it. A nightly sleep goal settles once the night is recorded, and a weekly average waits for the week to end.",
      "Streak is how many Days or weeks in a row you've met it, up to now. A hatched Day or week neither adds to it nor breaks it, and neither does a sick Day.",
      "4 wk and 12 wk are how often you met it, as {gold:gold bars}, leaving out hatched ones and today or this week. The past is judged against today's target, except the Daily goal, which uses each Day's own.",
      "Tap a row to change its goal, or + to add one. Before you save, it shows how often you'd have met the new target over the last 12 weeks. Any goal but the Daily goal can be removed.",
      "Changing the Daily goal is a rule change: it starts with the next Day and sets a {marker:Marker}. Other goals save at once, and never change what's blocked or earned.",
      "Counterfoil doesn't read your health app's sleep target. Set a matching one here if you want the two to agree.",
    ],
  },
  sleep: {
    for: "How my nights go, and how the Day after each one went.",
    read: [
      "A row per night, newest at the bottom, from 20:00 to 12:00. Its date is the Day you woke up. {night:Curfew's hours} are shaded.",
      "Each {sleep:bar} runs from bedtime to wake-up, as Health Connect recorded it. The number after it is time asleep, leaving out any time recorded as awake, or \"none\" when there's no record.",
      "The {gold:dashed gold lines} are your usual bedtime and wake-up over the last 4 weeks.",
      "At the right, up to three columns show how that Day went. A 1/3 card starts with only the first, \"Day\", and has room for two. A 2/3 or Full card starts with all three. Pick which ones show under \"Beside each night\" below.",
      "\"Day\" is your Curfew answer: {green:green} Yes, {mostly:half-filled green} Mostly, {crimson:red} No, and {gray:gray} no answer.",
      "\"Earned\", when picked, is Vouchers: a {green:green bar} with a {gold:gold tick} at the Daily goal. \"Distr\", when picked, is Distraction in {sources:each blocklist's color}, hatched when no device reported.",
      "A {marker:flag} by a date marks a Marker. Tap a row to pick its Day for the other cards; the picked row is lit.",
    ],
  },
  calendar: {
    for: "Whether I earn less on busy Days.",
    read: [
      "A column per Day over 4 weeks, ending with the picked Day's week. Busy calendar time rises above the middle line in {calendar:the calendar color}; Vouchers hang below it in {green:green}.",
      "All-day, free, declined, and canceled events are left out. Any other timed event counts, since a calendar can't say which are meetings. Overlapping events count once.",
      "The {gold:dashed gold line} is each Day's Daily goal, so it steps where the goal changed. The number at the left is the latest one. {marker:Thin lines} with flags mark Markers.",
      "The arrows step a week at a time. Tap a column to pick its Day for the other cards; the picked column is lit.",
      "Choose calendars in Voucher on your Android phone or tablet, under Rules, Sources.",
    ],
  },
  gooddays: {
    for: "What goes with my better and worse Days, nights, and focus stretches.",
    read: [
      "There are two kinds of findings. Most compare Days with something to Days without it, such as \"Anki Days\", \"Day after Workout\", or \"Night after Anki\". \"Focus stretch length\" compares single stretches instead. Findings are grouped by what changed. Sick Days are left out.",
      "What you did or had: Vouchers from a source, a {night:good night} (asleep at least as long as on half your nights), a busy Day (among your busiest third for calendar time), or late Distraction (15 minutes or more after 22:00).",
      "What changed: Vouchers from each source, \"Gave in\" (how often opening a blocked app or site ended in an Unlock), the Day's longest focus stretch, {gray:Distraction} minutes, {green:Days that went well} (how often your Curfew answer was Yes or Mostly), and {sleep:time asleep}.",
      "\"Focus stretch length\" compares stretches with at least 10 minutes of {salmon:Unlock time} in the hour before to stretches with less. It does the same for Distraction.",
      "The pill is the change, {green:green} when better and {crimson:red} when worse. The split bar counts the Days or stretches without (hollow) and with (filled).",
      "The bars say how sure it is that the difference isn't luck: 1 bar Low, 2 Medium, and 3 High. Anything less sure is hidden. Even among 3-bar findings, up to 1 in 20 may be luck.",
      "A finding is drawn in one of two ways, depending on how much room the card has. With less room (a 1/3 card, a phone, or a small window), it's two numbers with an arrow between them: the average without, then the average with. For example, \"39% → 22%\".",
      "With more room (a 2/3 or Full card on a tablet), it's two dots joined by a line, and all findings share one scale. The hollow dot is the average without, always at ×1, and the filled dot is the average with. For example, ×2 is twice as much and ×1/2 is half. Past ×8 or ×1/8, the dot stops at the edge with a chevron.",
      "Pairs that would mislead are left out. For example, sources are never compared with {gray:Distraction} minutes, since earning is what pays for Unlocks.",
      "Each side of a finding needs at least 8 Days, or 8 stretches from 5 different Days. Days with no record are left out, not counted as zero.",
      "These are things that go together, not proof that one causes the other.",
    ],
  },
});
