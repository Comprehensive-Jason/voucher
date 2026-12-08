// What each tablet card is for and how to read it, shown inside the card
// while arranging (Home.svelte). One entry per panel in lib/cards.ts' PANELS,
// so a new card can't ship without its explanation. Keep each one true to
// what the card's code does: when a card changes, change its entry here.
//
// A color, or a mark the card always draws in one color, is written
// {hue:words}, and the explanation shows those words in that color; the
// hues and the markup are in $core/about.ts.
//
// How they're written: the points follow the eye, layout first, then marks
// and colors, then what to tap, then fine print. One idea a point, in plain
// words; leave out what the card already says about itself.
import type { PanelId } from "./cards";
import { defineAbout } from "$core/about";

export const ABOUT = defineAbout<PanelId>()({
  insights: {
    for: "What my history turned up, and rule changes worth trying.",
    read: [
      "Each row is one finding, the biggest and surest first. Three show; scroll under \"N more\" for the rest.",
      "The sentence says what was found, with sources and blocklists in {sources:their own colors}. The pill is the change: {green:green} when better, {crimson:crimson} when worse, and {gold:gold} for a record.",
      "The picture is the evidence: Days without and with something (hollow and filled), the last two weeks against the usual {gray:dashed} line, an arrow from before a Marker to after it, the hours of the Day with {crimson:the ones that matter}, a record's bar, or the last Days' squares.",
      "The bars say how sure: 1 bar Low, 2 Medium, 3 High. Records and lapses are plain counts, so they have none.",
      "Tap a row to see what it rests on. The × hides a finding until it changes a lot, and shows its kind less for a while.",
      "\"Try …\" opens a rule change to test. Starting it sets a {marker:Marker}; tightenings start at once, the rest at 06:00.",
      "A running Experiment is a dashed row, \"Trying …, Day 5 of 14\". After 3 Days to settle and 14 measured, Before and after gives the verdict, with one notification on the phone. One runs at a time.",
      "With under two weeks of history, it counts down the Days to the first findings.",
    ],
  },
  earned: {
    for: "When my Vouchers came in, and from which sources.",
    read: [
      "Day shows one Day hour by hour, 06:00 to 06:00, with {night:Curfew's hours} shaded. Week and Month show a bar per Day. Swipe or use the arrows to go back.",
      "Each bar is split by source, {sources:one color each}, with its total on top.",
      "A {gold:gold star} marks when the Daily goal was met: the hour in Day, each Day in Week and Month. A {marker:flag} over a bar marks a Marker.",
      "In Day, a {sleep:faint band} shows time asleep (hatched when estimated), and a {calendar:thin lane} under the bars shows busy calendar time.",
      "The list below totals each source. Tap a bar to list just that hour or Day; tap it again to go back.",
    ],
  },
  heat: {
    for: "How each Day went, at a glance.",
    read: [
      "One square per Day, a column per week starting Monday. {green:Greener} means more Vouchers, measured against the Daily goal. A {gold:gold square} with a dot met the goal.",
      "A {marker:corner tick} marks a Day with a Marker.",
      "Swipe back for earlier weeks. Year fits the last 53 weeks into the same width.",
      "Tap a square to show that Day on the other cards. The outlined square is the picked Day; Today brings you back.",
    ],
  },
  distraction: {
    for: "How much time went to Distractions, when, and how much of it Unlocks allowed.",
    read: [
      "Bars are minutes in Distractions, {sources:one color per blocklist}. Apps on no blocklist count as Other. Day shows hours; Week and Month show a bar per Day.",
      "The {salmon:salmon outline} behind a bar is time Unlocks allowed. The {salmon:salmon triangle} under it counts the Vouchers torn.",
      "A hatched hour means Voucher wasn't watching for 15 minutes or more, so a low bar there means unknown, not none.",
      "In Day, a {sleep:faint band} shows time asleep (hatched when estimated), and a {calendar:thin lane} under the bars shows busy calendar time.",
      "\"Walked away 49 of 67\": of 67 times you opened a blocked app with nothing unlocked, 49 ended without an Unlock.",
      "Tap a bar to list that hour or Day.",
    ],
  },
  log: {
    for: "Exactly what happened on one Day, entry by entry.",
    read: [
      "Every Voucher earned, {salmon:Unlock}, and Marker, newest first. Earnings name the app and the task.",
      "The {gold:gold row} is when the Daily goal was met, with the Streak at that point.",
      "\"+0, Bank full, lost\" is a Voucher earned while the Bank was full. A {red:red row} is a Gap: time a device had Voucher off.",
      "A {sleep:moon} row is the night before, at its wake-up time, with hours asleep. A hollow moon means estimated.",
      "The arrows step back about half a year; older Days keep only their totals. A Day picked on another card opens here too.",
      "The × on a Marker you wrote removes it.",
    ],
  },
  pace: {
    for: "Whether I'm ahead of or behind my usual pace today.",
    read: [
      "The {green:green line} climbs with each Voucher today, or on the picked Day. The {green:dot} is now, with the count beside it.",
      "The {green:faint green band} is your usual range: at each hour, half of your last 30 Days were inside it. The whisker through the dot is that range now.",
      "The {gold:dashed gold line} is the Daily goal. The {gold:gold tick} on it is when you usually reach it.",
      "The Day runs 06:00 to 06:00 with {night:Curfew's hours} shaded. A {marker:thin line} marks a Marker, and a {calendar:thin lane} under the axis shows calendar events, which can explain a flat stretch.",
    ],
  },
  trend: {
    for: "Whether I'm earning more and spending less than before.",
    read: [
      "{green:Green} is Vouchers earned a Day, {salmon:salmon} is Vouchers torn on Unlocks, and the {ink:dotted ink line} is what you kept. Each is a 7-day average.",
      "The bold number at each line's right end is its latest; the faint one at the left is where it started.",
      "The {gold:dashed gold line} is the Daily goal. {marker:Thin lines} mark Markers, so a bend can be matched to what changed.",
      "The switch picks 12 weeks or 6 months. Today joins once it's over.",
    ],
  },
  when: {
    for: "Which hours of the Day I earn in.",
    read: [
      "Each row is a Day, or in Week and Month an average Day, with a cell per hour from 06:00. {green:Brighter green} means more Vouchers.",
      "Newest is at the bottom; scroll up for earlier rows. The picked Day's row is bold.",
      "The outlined column is your busiest hour overall, with its time above it.",
      "Empty Curfew hours are tinted {night:the night color}. A {marker:flag} after a date marks a Marker.",
    ],
  },
  runway: {
    for: "How long I hold out each morning before the first Unlock.",
    read: [
      "A row per week, newest at the bottom. Each {salmon:dot} is a Day's first Unlock, on the hours from 06:00: further right means a longer morning.",
      "A {salmon:hollow dot} under \"none\" is a Day with no Unlock at all.",
      "A {sleep:tick} marks when you woke (hollow when estimated, at 06:00 if you woke before it). From tick to dot is how long you held out after waking.",
      "The {gold:dashed gold line} is your typical first Unlock over the last 4 weeks. A {gray:fainter gray line} shows the 4 weeks before, when the two are 10 minutes or more apart.",
      "{night:Curfew's hours} are shaded. A {marker:flag} by a week's date marks a Marker.",
      "Tap a dot to pick its Day for the other cards. The picked Day is ringed.",
      "The From wake switch below measures each dot from that Day's wake-up instead of 06:00, and the dashed lines become your usual time from waking. Days with only an estimated wake-up are left out, since that estimate can be the Unlock itself.",
    ],
  },
  strength: {
    for: "Whether meeting the Daily goal is becoming a habit.",
    read: [
      "The {gold:gold line} is a habit score from 0% to 100%. Each goal Day nudges it up and each miss nudges it down, so a miss dents it but never resets it.",
      "{green:Green ticks} along the bottom are goal Days. A {crimson:crimson bar} is a lapse, a run of missed Days, drawn once a goal Day ends it. A {crimson:faint crimson band} marks a lapse longer than usual.",
      "The number at the right is the latest score. The {gold:ring} two weeks back shows that Day's score, to compare.",
      "\"Lapses: usually 2 Days\" is your typical lapse, once there are 3.",
      "{marker:Thin lines} mark Markers. Today joins once it's over.",
    ],
  },
  streaks: {
    for: "Which sources I'm keeping up, Day after Day.",
    read: [
      "A row per source that's on, and a square per Day, filled in {sources:the source's color} when it earned at least one Voucher.",
      "The number at the right is the source's run of Days up to now; Today doesn't break it while the Day is still going. The longest run going is in {ink:ink}.",
      "Scroll sideways for earlier Days. A {marker:corner tick} marks a Day with a Marker.",
      "Tap a square to pick its Day for the other cards; its column gets an outline.",
    ],
  },
  records: {
    for: "My bests, to try to beat.",
    read: [
      "Most Vouchers in a Day, longest Streak, most goal Days in a Monday-to-Sunday week, latest first Unlock, and most Vouchers from one source in a Day.",
      "Each shows its {gold:value} and when it was set. {gold:\"New\"} marks a record set today.",
    ],
  },
  best: {
    for: "When each kind of work goes best.",
    read: [
      "A row per source, showing which hours from 06:00 to 06:00 its Vouchers come in, added up over the range you pick.",
      "Each row is scaled to its own busiest hour, so compare shapes, not heights, between rows.",
      "The busiest hour's bar is solid, with its time above it. {night:Curfew's hours} are shaded.",
      "The switch picks the range: 4 weeks, 12 weeks, 6 months, or all.",
    ],
  },
  replay: {
    for: "How a week, month, or year went, in eight numbers.",
    read: [
      "Top row: Vouchers a Day in {green:green}, and the share of Days that met the Daily goal in {gold:gold}.",
      "Middle row: the top source {sources:in its own color} with its share of Vouchers, the clock hour that earned the most in {green:green}, and Distraction minutes a Day in {ink:ink}.",
      "Bottom row: the share of Days that went well (Yes or Mostly at Curfew) in {green:green}, time asleep a night in {sleep:the sleep color}, and calendar events a Day in {calendar:the calendar color}.",
      "Days with nothing recorded are left out, not counted as none. Today counts only when it's the period's only Day.",
      "It shows the period holding the picked Day; the arrows step through periods. Week and Month switch with the other cards; Year is this card's own.",
    ],
  },
  focus: {
    for: "Whether I'm focusing in longer stretches.",
    read: [
      "A stretch is unbroken time in one source. Switching between its apps or sites, or a break under 2 minutes, doesn't end it.",
      "The {ink:ink line} is each period's typical stretch. The number at its right end is the latest; the faint one over the first column is where it started.",
      "Each {gray:gray column} is the usual range: half of that period's stretches fall inside it.",
      "Week shows the last 7 Days, Month the last 5 weeks, and Year the last 12 months. A {marker:flag} over a column marks a Marker.",
    ],
  },
  verdicts: {
    for: "Whether the Daily goal measures what I care about.",
    read: [
      "The table counts your answers to the Curfew question, \"Did today go the way you wanted?\", over the last 8 weeks, split by goal met or missed.",
      "Look at the mismatches: goal Days that went badly, and missed Days that went well. Many of them mean the goal or the sources may be weighing the wrong things.",
      "The strip is the last 4 weeks, a square a Day: {green:bright green} Yes, {mostly:half-filled} Mostly, {crimson:crimson} No, and {gray:gray} no answer. A {gold:gold frame} met the goal; a {marker:corner tick} marks a Marker.",
      "From 10 answers on, the line underneath says what the mismatches suggest.",
    ],
  },
  compare: {
    for: "Whether a change worked.",
    read: [
      "Pick a Marker with the arrows in the title. The card compares the 14 Days before it with 14 Days after, skipping the first 3 after it while things settle.",
      "The arrow is {green:green} when a row moved the good way and {crimson:crimson} when it moved the bad way. Calendar events have no good way, so theirs is {ink:ink}. \"=\" means it barely moved: under 15%, or 2 points for a share.",
      "Days with nothing recorded are left out.",
      "The line underneath asks whether the change in Vouchers could be luck. \"Likely real\" means at most 1 in 10 same-length stretches elsewhere in your history differ as much.",
    ],
  },
  reasons: {
    for: "What pulls me toward an Unlock.",
    read: [
      "Each row is a reason you tapped after an Unlock (\"Why now?\") in the last 4 weeks, most common first, with a {salmon:bar} and its count.",
      "The four cells split each reason by time of Day: Morning 06 to 12, Afternoon 12 to 17, Evening 17 to 22, and Night 22 to 06. {salmon:Deeper salmon} means more.",
      "The line on top says how many Unlocks had a reason.",
    ],
  },
  planned: {
    for: "Whether time I planned went where I planned it.",
    read: [
      "A time block is a task with a start time and a duration in your task manager.",
      "Each block's minutes split into Distraction in {sources:each blocklist's color}, time {green:in sources}, elsewhere (other apps, or away), and hatched for no data.",
      "Only Distraction counts as lost. The number at the top is the share of planned time lost, not counting no data.",
      "A {salmon:salmon outline} marks minutes an Unlock was open, with the Distraction used in it filled inside. An unused Unlock costs nothing. Distraction with no outline came from a device that wasn't blocking.",
      "Day shows the picked Day's blocks at their times, with {night:Curfew's hours} shaded and a check over each done block.",
      "Week and Month show a column per Day, as tall as its share lost, split the same way. {marker:Thin lines} mark Markers, and the picked Day is lit.",
      "Devices don't say which app each minute was in, so a block's Distraction is shared out by the Day's totals. When a device sent no times (Windows never does), Distraction isn't known, and what would be elsewhere shows as no data.",
    ],
  },
});
