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
// words; leave out what the card already says about itself. A card with
// tabs explains each one on its own (`views`), and its explanation follows
// the open tab.
import type { PanelId } from "./cards";
import { defineAbout } from "$core/about";

export const ABOUT = defineAbout<PanelId>()({
  insights: {
    for: "What my history turned up, and rule changes worth trying.",
    read: [
      "There are two kinds of rows. Most are observations: something changed, keeps happening, or goes with something else. Some also have a \"Try …\" button, which suggests changing a rule to improve what was found: Curfew, Unlock length, or the Daily goal.",
      "An Experiment waiting for \"Keep it or go back\" comes first, then the strongest finding with a \"Try …\" button, then the biggest and surest. The top row sits raised. After the first three and any running Experiment, the rest follow under \"N more\".",
      "The sentence says what was found, with sources and blocklists in {sources:their own colors}. The pill is the number found: {green:green} when better and {crimson:red} when worse.",
      "The picture matches the finding: dots for Days without (hollow) and with (filled), a line of recent Days over the usual ({gray:dashed}), an arrow from before a Marker to after it, the Day's hours with the ones named in {crimson:red}, recent Days as squares, or a goal's weeks as bars, with the last 4 in color.",
      "The bars say how sure: 1 bar Low, 2 Medium, and 3 High. A run of missed goal Days is a plain count, so it has none.",
      "Tap a row for the evidence: a bigger picture with labels, and the numbers behind it. The × hides a finding until it changes a lot, and ranks that kind lower for a while.",
      "\"Try …\" opens the rule change, when it starts, and when its verdict comes. Starting it begins an Experiment and sets a {marker:Marker}. A stricter rule starts at once; a looser one, or a new Daily goal, waits until 06:00.",
      "A running Experiment is a dashed row, such as \"Trying …, Day 5 of 14\". Its first 3 Days settle and the next 14 are measured; then Before and after gives the verdict, with one notification on the phone, and the row asks \"Keep it or go back\". One runs at a time.",
      "With under two weeks of history, it counts down the Days to the first findings, with a bar for how far along each kind is. Sick Days are left out of every finding.",
    ],
  },
  earned: {
    for: "When my Vouchers came in, and from which sources.",
    read: [
      "Day shows one Day hour by hour, 06:00 to 06:00, with {night:Curfew's hours} shaded and, on today, a {ink:thin white line} at the time now. Week and Month show a bar per Day. Swipe or use the arrows to go back.",
      "Each bar is split by source, {sources:one color each}, with its total on top (in Month, only on the busiest and picked Days).",
      "A {gold:gold star} under a bar marks when the Daily goal was met: the hour in Day, each Day in Week and Month. A {marker:flag} over a bar marks a Marker.",
      "In Day, a {sleep:faint band with a solid top edge} shows time asleep from Health Connect (with none shown, Connect lets this phone read it), and a {calendar:thin lane} under the bars shows busy calendar time.",
      "The list below totals each source. Tap a bar to list just that hour or Day; tap it again to go back. In Week and Month, the Daily goal's count leaves out sick Days.",
    ],
  },
  heat: {
    for: "How each Day went, at a glance.",
    read: [
      "One square per Day, a column per week starting Monday. {green:Greener} means more Vouchers, measured against the Daily goal. A {gold:gold square} with a dot is a Day that met the goal.",
      "A {marker:corner tick} marks a Day with a Marker. A {sick:plus} is a sick Day, and the legend counts those of the last 3 months.",
      "Swipe back for earlier weeks. Year fits the last 53 weeks into the same width.",
      "Tap a square to show that Day on the other cards. The outlined square is the picked Day; Today brings you back.",
    ],
  },
  distraction: {
    for: "How much time went to Distractions, when, and how much time Unlocks allowed.",
    read: [
      "Day shows one Day hour by hour, 06:00 to 06:00, with {night:Curfew's hours} shaded and, on today, a {ink:thin white line} at the time now. Week and Month show a bar per Day.",
      "Bars are minutes in Distractions, {sources:one color per blocklist}. Minutes from a blocklist you've since deleted show in {gray:gray} as Other.",
      "The {salmon:salmon outline} over a bar is time Unlocks allowed. The {salmon:salmon triangle} under it counts the Vouchers torn. Month shows just the number, or just the triangle when the numbers don't fit.",
      "A hatched hour means a device wasn't watching for 15 minutes or more, so the bar there may be too low.",
      "In Day, a {sleep:faint band with a solid top edge} shows time asleep from Health Connect (with none shown, Connect lets this phone read it), and a {calendar:thin lane} under the bars shows busy calendar time.",
      "\"Walked away\" shows your own counts for the Day or Days shown. For example, \"49 of 67\" means that of 67 times you opened a blocked app with nothing unlocked, 49 ended without an Unlock.",
      "Tap a bar to list that hour or Day.",
    ],
    // The All apps tab: shown in place of the above while it's open.
    views: {
      all: {
        for: "Where all the time on my phone, tablet, and PC went, app by app, blocked or not.",
        read: [
          "Day shows one Day hour by hour, 06:00 to 06:00, with {night:Curfew's hours} shaded and, on today, a {ink:thin white line} at the time now. Week and Month show a bar per Day. The list ranks the apps over what's in view, each with a bar measured against the top one.",
          "Every app on your phone, tablet, and PC counts together. When two are in use at once, only the one you touched last counts.",
          "Apps show in {sources:blocklist colors} when blocked, {green:green} when they're Focused time apps, {browser:dark gray} for browsers marked Sites, and {gray:gray} otherwise. Blocked time sits at the bottom of each bar, so switching from Distractions shrinks each bar into that part.",
          "A {marker:flag} over a bar marks a Marker.",
          "Tap a bar for its total and to list just that hour or Day. Tap an app for its Days and to add it to a blocklist.",
          "Websites count as their browser, marked Sites, whose sites you block instead.",
        ],
      },
    },
  },
  log: {
    for: "Exactly what happened on one Day, entry by entry.",
    read: [
      "All Vouchers earned, {salmon:Unlocks}, and Markers, newest to oldest. Earned Vouchers name the source and what you did.",
      "The {gold:gold row} is when the Daily goal was met, with the Streak at that point. On a sick Day it leaves the Streak out.",
      "\"+0\" with \"(Bank full, lost)\" and a hollow square is a Voucher earned while the Bank was full. A {red:dashed red ring} marks a Gap: time a device had Voucher off.",
      "A {sleep:moon} row is the night before, from Health Connect, at its wake-up time with hours asleep.",
      "The arrows step back about half a year; older Days keep only their totals. A Day picked on another card opens here too.",
      "A {sick:strip at the top} marks a sick Day. Once the Day you marked it in is over, Undo makes it an ordinary Day again, so its Daily goal counts for the Streak.",
      "The × on a Marker you wrote removes it.",
    ],
  },
  pace: {
    for: "Whether I'm ahead of or behind my usual pace today.",
    read: [
      "The chart runs from 06:00 to 06:00, with {night:Curfew's hours} shaded and, on today, a {ink:thin white line} at the time now. The {green:green line} climbs with each Voucher earned on the Day shown.",
      "The {green:dot} is the count so far, or the final count on a past Day.",
      "The {green:faint green band} is your usual range: at each hour, the middle half of the 30 Days before (or fewer, with less history) were inside it.",
      "The {green:capped green line} at the dot's time shows that range, with its numbers beside it, such as \"usual 7 to 16\". A dot above the line means you're ahead of your usual pace, and below it, behind.",
      "The {gold:dashed gold line} is the Daily goal, with its number at the left. The {gold:gold tick} on it is when you usually reach it, on Days you do.",
      "A {marker:thin line} with a flag marks a Marker. A {calendar:thin lane} under the chart shows busy calendar time, which can explain a flat stretch.",
    ],
  },
  trend: {
    for: "Whether I'm earning more and spending less than before.",
    read: [
      "{green:Green} is Vouchers earned a Day, {salmon:salmon} is Vouchers torn on Unlocks, and the {ink:dotted white line} is the net, earned minus torn. Each is a 7-day average. Below zero, you spent Vouchers saved in the Bank.",
      "The bold numbers at the right are the latest averages for earned and torn. Faint numbers at the left, where they fit, show where they started.",
      "The {gold:dashed gold line} is today's Daily goal, with its number at the left. {marker:Thin lines} with flags mark Markers, so a bend can be matched to what changed.",
      "The switch picks 12 weeks or 6 months. Today joins once it's over. Sick Days are left out, so the lines run level across them.",
    ],
  },
  when: {
    for: "Which hours of the Day I earn in.",
    read: [
      "Each row is a Day. In Week and Month, each row is the average Day of that week or month. Each cell is an hour from 06:00, and {green:brighter green} means more Vouchers.",
      "Newest is at the bottom; scroll up for earlier rows. The row with the picked Day has a bold label and outlined cells.",
      "The outlined column is your busiest hour across all the rows, even ones scrolled out of view, with its time at the top. Today joins it, and the averages, once it's over.",
      "Curfew hours with no Vouchers are tinted {night:the night color}. A {marker:flag} after a row's label marks a Marker.",
    ],
  },
  runway: {
    for: "How long I hold out each morning before the first Unlock.",
    read: [
      "A row per week, newest at the bottom; scroll up for earlier weeks. Each {salmon:dot} is a Day's first Unlock, on a clock that starts at 06:00: further right means a longer morning. Today joins once it's over.",
      "A {salmon:hollow dot} in the \"none\" column is a Day with no Unlock at all.",
      "A {sleep:tick} marks when you woke, from Health Connect, and the gap from tick to dot is how long you held out after waking. Wake-ups before 06:00 sit at the left edge, so their gap looks shorter than it was.",
      "The {gold:dashed gold line} is your usual first Unlock over the last 4 weeks. A {gray:fainter gray line} shows the 4 weeks before, when the two are 10 minutes or more apart. Days with no Unlock don't count toward either.",
      "{night:Curfew's hours} are shaded. A {marker:flag} on a dot marks a Marker that Day.",
      "Tap a dot to pick its Day for the other cards. The picked Day is ringed.",
      "The \"From wake\" switch below measures each dot from that Day's wake-up instead of 06:00, and the dashed lines become your usual time from waking. The ticks and Curfew's shading go away, and Days without a wake-up from Health Connect are left out.",
    ],
  },
  strength: {
    for: "Whether meeting the Daily goal is becoming a habit.",
    read: [
      "The {gold:gold line} is a habit score from 0% to 100%. Each goal Day nudges it up and each miss nudges it down, so a miss dents it but never resets it.",
      "{green:Green ticks} along the bottom are goal Days. A {crimson:red bar} is a lapse: missed Days in a row between two goal Days. A {crimson:faint red band} marks a lapse longer than usual.",
      "The number at the right is the latest score.",
      "Once you've had 3 lapses, the top right says how long they usually last, such as \"Lapses: usually 2 Days\". From 9 lapses on, it covers the last 6 and adds how the earlier ones differed, for example \"down from 3\".",
      "{marker:Thin lines} with flags mark Markers. Today joins once it's over. Sick Days are left out.",
    ],
  },
  streaks: {
    for: "Which sources I'm keeping up, Day after Day.",
    read: [
      "A row per source that's on, and a square per Day, filled in {sources:the source's color} when it earned at least one Voucher.",
      "The number at the right is how many Days in a row the source has earned, up to now. A source that hasn't earned yet today keeps its run until the Day is over. The source with the longest current run is in {ink:white}.",
      "Scroll sideways for earlier Days. A {marker:corner tick} marks a Day with a Marker.",
      "Tap a square to pick its Day for the other cards; its column gets an outline.",
    ],
  },
  records: {
    for: "My bests, to try to beat.",
    read: [
      "Each record shows its {gold:value} and when you first set it: the Day, the last Day of a Streak, or the Monday of a week.",
      "{gold:\"New\"} marks a record set today.",
      "The latest first Unlock only counts Days that had an Unlock. That record and the most from one source go back about half a year, as far as the Log keeps its entries.",
    ],
  },
  best: {
    for: "When I earn the most from each source.",
    read: [
      "A row per source that earned in the range you pick. Each bar adds up that hour's Vouchers over the range, from 06:00 to 06:00, in {sources:the source's color}.",
      "Each row is scaled to its own busiest hour, so compare shapes, not heights, between rows.",
      "The busiest hour's bar is in full color, with its time above it, and the rest are dimmed. {night:Curfew's hours} are shaded.",
      "The switch picks the range. All goes back about half a year, as far as the Log keeps its entries.",
    ],
  },
  replay: {
    for: "How my week, month, or year went, in eight boxes.",
    read: [
      "It covers the week, month, or year that the picked Day is in, and the arrows go to the one before or after. Picking Week or Month here also switches the other cards; Year changes only this one.",
      "The amounts are averages, not totals, so a week can be compared with a year. For example, \"Vouchers a Day\" is how many you earned on an average Day, not how many you earned all week.",
      "\"Busiest hour\" is the clock hour that earned the most Vouchers. \"Days went well\" is the share of your Curfew answers that were Yes or Mostly.",
      "The Log keeps its entries for about half a year, so in Year, the top source, the busiest hour, and Distraction may cover only part of the year.",
      "A Day with no sleep, calendar, Distraction, or Curfew answer on record is left out of that box, not counted as zero. Today is left out until it's over, unless it's the only Day so far. Sick Days are left out of every box.",
    ],
  },
  focus: {
    for: "Whether I'm focusing in longer stretches.",
    read: [
      "A stretch is a minute or more of unbroken time in one source. Switching between its apps or sites, or a break under 2 minutes, doesn't end it; switching to another source does.",
      "Week has a column for each of the last 7 Days with stretches, Month for each of the last 5 weeks, and 6 months for each of the last 6 months.",
      "The {ink:white line} joins each column's typical stretch. The number at the right is the latest. With 4 or more columns, a faint number by the first one shows where it started.",
      "Each {gray:gray box} is the usual range: the middle half of that period's stretches fall inside it.",
      "A {marker:flag} over a column marks a Marker.",
    ],
  },
  verdicts: {
    for: "Whether the Daily goal measures what I care about.",
    read: [
      "The table counts your answers to the Curfew question, \"Did today go the way you wanted?\", over the last 8 weeks, split by goal met or missed.",
      "Look for mismatches. Many No answers on goal Days can mean the goal counts the wrong work. Many Yes or Mostly answers on missed Days can mean it asks too much.",
      "The strip is the last 4 weeks, a square a Day: {green:bright green} Yes, {mostly:half-filled green} Mostly, {crimson:red} No, and {gray:gray} no answer. A {gold:gold frame} means the goal was met; a {marker:corner tick} marks a Marker, and a {sick:plus} a sick Day.",
      "From 10 answers on, the line underneath says whether either mismatch is common. It skips a row with fewer than 4 answers.",
    ],
  },
  compare: {
    for: "Whether a change worked.",
    read: [
      "The card compares the 14 Days before a Marker with 14 Days after, skipping the Marker's Day and the next 2 while things settle. Step through the Markers with the arrows at the top. The Marker's name sits at the top left of the table; slide a long one sideways to read the rest.",
      "Each row's arrow points the way its number moved. It's {green:green} when that's good and {crimson:red} when it's bad. For calendar events neither way is better, so their arrow is {ink:white}.",
      "\"=\" means the change was small: under 2 points for rows shown in %, under 20 minutes for sleep, or under 15% for the rest.",
      "With enough history, the line under the table shows how often Vouchers a Day swung at least this much elsewhere in your history. At 10% or less it says \"Likely real\"; otherwise it says \"Could be chance\".",
      "A Marker near the start of your history has fewer Days before it, and a recent one fewer after.",
      "Rows from devices or calendars leave out Days with no record. Vouchers, goal Days, and Unlocked minutes count every Day but sick Days, which no row counts.",
    ],
  },
  reasons: {
    for: "What pulls me toward an Unlock.",
    read: [
      "Each row is a reason you tapped after an Unlock (\"Why now?\") in the last 4 weeks, most common first. If you tear again to keep going and don't answer, the last reason counts again. The {salmon:bar} and the number beside it count how often. The top reason's bar is in full color, and the rest are dimmed.",
      "Waiting is for a wait that nothing quick would fit. If you could name a quick task and skipped it, that's Avoiding a task.",
      "The four cells split each reason by time of Day: Morning 06:00 to 12:00, Afternoon 12:00 to 17:00, Evening 17:00 to 22:00, and Night 22:00 to 06:00. {salmon:Brighter salmon} means more.",
    ],
  },
});
