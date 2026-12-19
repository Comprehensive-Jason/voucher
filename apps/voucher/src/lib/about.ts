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
      "There are two kinds of rows. Most are observations: something changed, keeps happening, or goes with something else. Some also have a \"Try …\" button, which suggests changing a rule to improve what was found: Curfew, Unlock length, or the Daily goal.",
      "The biggest and surest come first, and the top one sits raised. After the first three and any running Experiment, the rest follow under \"N more\".",
      "The sentence says what was found, with sources and blocklists in {sources:their own colors}. The pill is the number found: {green:green} when better, {crimson:red} when worse, and {gold:gold} for a new best.",
      "The picture matches the finding: dots for Days without (hollow) and with (filled), a line of recent Days over the usual ({gray:dashed}), an arrow from before a Marker to after it, the Day's hours with the ones named in {crimson:red}, a new best's bar in {gold:gold}, or recent Days as squares.",
      "The bars say how sure: 1 bar Low, 2 Medium, and 3 High. Records and lapses are plain counts, so they have none.",
      "Tap a row for the evidence: a bigger picture with labels, and the numbers behind it. The × hides a finding until it changes a lot, and ranks that kind lower for a while.",
      "\"Try …\" opens the rule change, when it starts, and when its verdict comes. Starting it begins an Experiment and sets a {marker:Marker}. A stricter rule starts at once; a looser one, or a new Daily goal, waits until 06:00.",
      "A running Experiment is a dashed row, such as \"Trying …, Day 5 of 14\". Its first 3 Days settle and the next 14 are measured; then Before and after gives the verdict, with one notification on the phone, and the row asks \"Keep it or go back\". One runs at a time.",
      "With under two weeks of history, it counts down the Days to the first findings, with a bar for how far along each kind is.",
    ],
  },
  earned: {
    for: "When my Vouchers came in, and from which sources.",
    read: [
      "Day shows one Day hour by hour, 06:00 to 06:00, with {night:Curfew's hours} shaded. Week and Month show a bar per Day. Swipe or use the arrows to go back.",
      "Each bar is split by source, {sources:one color each}, with its total on top (in Month, only on the busiest and picked Days).",
      "A {gold:gold star} under a bar marks when the Daily goal was met: the hour in Day, each Day in Week and Month. A {marker:flag} over a bar marks a Marker.",
      "In Day, a {sleep:faint band with a solid top edge} shows time asleep from Health Connect (with none shown, Connect lets this phone read it), and a {calendar:thin lane} under the bars shows busy calendar time.",
      "The list below totals each source. Tap a bar to list just that hour or Day; tap it again to go back.",
    ],
  },
  heat: {
    for: "How each Day went, at a glance.",
    read: [
      "One square per Day, a column per week starting Monday. {green:Greener} means more Vouchers, measured against the Daily goal. A {gold:gold square} with a dot is a Day that met the goal.",
      "A {marker:corner tick} marks a Day with a Marker.",
      "Swipe back for earlier weeks. Year fits the last 53 weeks into the same width.",
      "Tap a square to show that Day on the other cards. The outlined square is the picked Day; Today brings you back.",
    ],
  },
  distraction: {
    for: "How much time went to Distractions, when, and how much time Unlocks allowed.",
    read: [
      "Day shows one Day hour by hour, 06:00 to 06:00, with {night:Curfew's hours} shaded. Week and Month show a bar per Day.",
      "Bars are minutes in Distractions, {sources:one color per blocklist}. Minutes from a blocklist you've since deleted show in {gray:gray} as Other.",
      "The {salmon:salmon outline} over a bar is time Unlocks allowed. The {salmon:salmon triangle} under it counts the Vouchers torn (just the number in Month).",
      "A hatched hour means a device wasn't watching for 15 minutes or more, so the bar there may be too low.",
      "In Day, a {sleep:faint band with a solid top edge} shows time asleep from Health Connect (with none shown, Connect lets this phone read it), and a {calendar:thin lane} under the bars shows busy calendar time.",
      "\"Walked away\" shows your own counts for the Day or Days shown. For example, \"49 of 67\" means that of 67 times you opened a blocked app with nothing unlocked, 49 ended without an Unlock.",
      "Tap a bar to list that hour or Day.",
    ],
  },
  log: {
    for: "Exactly what happened on one Day, entry by entry.",
    read: [
      "All Vouchers earned, {salmon:Unlocks}, and Markers, newest to oldest. Earned Vouchers name the source and what you did.",
      "The {gold:gold row} is when the Daily goal was met, with the Streak at that point.",
      "\"+0\" with \"(Bank full, lost)\" and a hollow square is a Voucher earned while the Bank was full. A {red:dashed red ring} marks a Gap: time a device had Voucher off.",
      "A {sleep:moon} row is the night before, from Health Connect, at its wake-up time with hours asleep.",
      "The arrows step back about half a year; older Days keep only their totals. A Day picked on another card opens here too.",
      "The × on a Marker you wrote removes it.",
    ],
  },
  pace: {
    for: "Whether I'm ahead of or behind my usual pace today.",
    read: [
      "The Day runs 06:00 to 06:00, with {night:Curfew's hours} shaded. The {green:green line} climbs with each Voucher today, or on the picked Day.",
      "The {green:dot} is the count so far, or the final count on a past Day.",
      "The {green:faint green band} is your usual range: at each hour, half of the 30 Days before were inside it. The whisker through the dot is that range at the dot's hour.",
      "The {gold:dashed gold line} is the Daily goal. The {gold:gold tick} on it is when you usually reach it.",
      "A {marker:thin line} marks a Marker. A {calendar:thin lane} under the axis shows calendar events, which can explain a flat stretch.",
    ],
  },
  trend: {
    for: "Whether I'm earning more and spending less than before.",
    read: [
      "{green:Green} is Vouchers earned a Day, {salmon:salmon} is Vouchers torn on Unlocks, and the {ink:dotted white line} is what you kept, earned minus torn. Each is a 7-day average.",
      "Earned and torn show their latest average in bold at the right, and where they started, faint, at the left.",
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
      "A {salmon:hollow dot} in the \"none\" column is a Day with no Unlock at all.",
      "A {sleep:tick} marks when you woke, from Health Connect. Wake-ups before 06:00 sit at the left edge. From tick to dot is how long you held out after waking.",
      "The {gold:dashed gold line} is your typical first Unlock over the last 4 weeks. A {gray:fainter gray line} shows the 4 weeks before, when the two are 10 minutes or more apart.",
      "{night:Curfew's hours} are shaded. A {marker:flag} by a week's date marks a Marker.",
      "Tap a dot to pick its Day for the other cards. The picked Day is ringed.",
      "The From wake switch below measures each dot from that Day's wake-up instead of 06:00, and the dashed lines become your usual time from waking. Days without a wake-up from Health Connect are left out.",
    ],
  },
  strength: {
    for: "Whether meeting the Daily goal is becoming a habit.",
    read: [
      "The {gold:gold line} is a habit score from 0% to 100%. Each goal Day nudges it up and each miss nudges it down, so a miss dents it but never resets it.",
      "{green:Green ticks} along the bottom are goal Days. A {crimson:red bar} is a lapse, a run of missed Days, drawn once a goal Day ends it. A {crimson:faint red band} marks a lapse longer than usual.",
      "The number at the right is the latest score. The {gold:ring} two weeks back shows that Day's score, to compare.",
      "\"Lapses: usually 2 Days\" is how long a lapse usually lasts, once there are 3. From 9 on it covers the last 6, and \"down from 3\" is what earlier ones were.",
      "{marker:Thin lines} mark Markers. Today joins once it's over.",
    ],
  },
  streaks: {
    for: "Which sources I'm keeping up, Day after Day.",
    read: [
      "A row per source that's on, and a square per Day, filled in {sources:the source's color} when it earned at least one Voucher.",
      "The number at the right is how many Days in a row the source has earned. Today doesn't break a run while it's still going. The longest run is in {ink:white}.",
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
      "Middle row: the top source {sources:in its own color} with its share of Vouchers, the clock hour that earned the most in {green:green}, and Distraction minutes a Day in {ink:white}.",
      "Bottom row: the share of Days that went well (Yes or Mostly at Curfew) in {green:green}, time asleep a night in {sleep:the sleep color}, and calendar events a Day in {calendar:the calendar color}.",
      "It shows the period holding the picked Day; the arrows step through periods. Week and Month switch with the other cards; Year is this card's own.",
      "Sleep, calendar, Distraction, and Curfew numbers leave out Days with no record, instead of counting them as none. Today counts only when it's the period's only Day.",
    ],
  },
  focus: {
    for: "Whether I'm focusing in longer stretches.",
    read: [
      "A stretch is unbroken time in one source. Switching between its apps or sites, or a break under 2 minutes, doesn't end it.",
      "A column is a Day in Week, a week in Month, or a month in Year: the last 7, 5, or 12 that have stretches.",
      "The {ink:white line} is each column's typical stretch. The number at its right end is the latest; the faint one over the first column is where it started.",
      "Each {gray:gray column} is the usual range: half of that period's stretches fall inside it.",
      "A {marker:flag} over a column marks a Marker.",
    ],
  },
  verdicts: {
    for: "Whether the Daily goal measures what I care about.",
    read: [
      "The table counts your answers to the Curfew question, \"Did today go the way you wanted?\", over the last 8 weeks, split by goal met or missed.",
      "Look at the mismatches: goal Days that went badly and missed Days that went well. Many of them mean the goal or the sources may be weighing the wrong things.",
      "The strip is the last 4 weeks, a square a Day: {green:bright green} Yes, {mostly:half-filled} Mostly, {crimson:red} No, and {gray:gray} no answer. A {gold:gold frame} means the goal was met; a {marker:corner tick} marks a Marker.",
      "From 10 answers on, the line underneath says what the mismatches suggest.",
    ],
  },
  compare: {
    for: "Whether a change worked.",
    read: [
      "The card compares the 14 Days before a Marker with 14 Days after, skipping the Marker's Day and the next 2 while things settle. Step through the Markers with the arrows at the top.",
      "Each row's arrow points the way its number moved. It's {green:green} when that's good and {crimson:red} when it's bad. For calendar events neither way is better, so their arrow is {ink:white}.",
      "\"=\" means the change was small: under 2 points for rows shown in %, under 20 minutes for sleep, or under 15% for the rest.",
      "With enough history, the line under the table shows how often Vouchers a Day swung at least this much elsewhere in your history. At 10% or less it says \"Likely real\"; otherwise it says \"Could be chance\".",
      "A Marker near the start of your history has fewer Days before it, and a recent one fewer after.",
      "Rows from devices or calendars leave out Days with no record. Vouchers, goal Days, and Unlocked minutes count every Day.",
    ],
  },
  reasons: {
    for: "What pulls me toward an Unlock.",
    read: [
      "Each row is a reason you tapped after an Unlock (\"Why now?\") in the last 4 weeks, most common first, with a {salmon:bar} and its count. The top reason is in {salmon:full color}, the rest dimmed.",
      "The four cells split each reason by time of Day: Morning 06 to 12, Afternoon 12 to 17, Evening 17 to 22, and Night 22 to 06. {salmon:Deeper salmon} means more.",
      "The line on top says how many Unlocks had a reason.",
    ],
  },
  planned: {
    for: "Whether time I planned went where I planned it.",
    read: [
      "A time block is a task with a start time and a duration in your task manager.",
      "Each block's minutes split into Distraction in {sources:each blocklist's color}, time {green:in sources}, elsewhere (other apps, or away), and hatched for no data.",
      "Only Distraction counts as lost, and time in sources isn't checked against the block's task. The bar and number at the top are the share of planned time in view that was lost, not counting no data.",
      "A {salmon:salmon outline} marks minutes an Unlock was open, with the Distraction used in it filled inside. Unlock minutes not spent on Distraction aren't lost. Distraction with no outline came from a device that wasn't blocking.",
      "Day shows the picked Day's blocks at their times, with {night:Curfew's hours} shaded and a check over each done block.",
      "Week and Month show a column per Day, as tall as its share lost and split by blocklist, with the share an Unlock was open {salmon:outlined}. {marker:Thin lines} mark Markers, and the picked Day is lit.",
      "Devices don't say which app each minute was in, so a block's Distraction is split among blocklists by the Day's totals. When a device sent its minutes without times, or none sent any (Windows doesn't), Distraction isn't known, and what would be elsewhere shows as no data.",
    ],
  },
});
