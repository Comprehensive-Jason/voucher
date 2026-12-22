package io.github.comprehensivejason.voucher

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.util.SizeF
import android.util.TypedValue
import android.os.SystemClock
import android.text.SpannableString
import android.text.format.DateUtils
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.roundToInt

/**
 * The home-screen widget, in each of the Today screen's five states: locked,
 * running, Curfew, full, and empty. The Bank is a stack of Vouchers like the
 * Today screen's: tap the front Voucher's body to tear one, its stub to open
 * Voucher. Under it, today's goal as gold segments with the streak, the sources
 * closest to their next Voucher, and on a large widget the last seven Days.
 * Each widget is drawn for the exact sizes its launcher gives it ([fitFor]),
 * so the Voucher, its type, and what shows under it follow the widget's size.
 */
class VoucherWidget : AppWidgetProvider() {
    override fun onUpdate(ctx: Context, manager: AppWidgetManager, ids: IntArray) {
        val last = Surfaces.last
        if (last != null) return updateAll(ctx, last)
        // No pass has run in this process yet, as after a restart or an update:
        // draw from the saved status now, then ask for a pass to bring it up to
        // date. Android may refuse that start in the background; the widget
        // then keeps the saved status until the Enforcer next runs.
        updateAll(ctx, Enforcer.decide(ctx, Store.lastStatus(ctx), Store.connection(ctx)))
        EnforcerService.start(ctx)
    }

    /** Resized: draw it again for its new size. */
    override fun onAppWidgetOptionsChanged(ctx: Context, manager: AppWidgetManager, id: Int, options: android.os.Bundle) {
        updateAll(ctx, Surfaces.last ?: Enforcer.decide(ctx, Store.lastStatus(ctx), Store.connection(ctx)))
    }

    companion object {
        private fun nameOf(s: JSONObject) = s.optString("name").ifEmpty { s.optString("id") }

        fun colorOf(s: JSONObject): Int = VoucherColors.source(s)

        /**
         * How the widget is laid out at one [size]: which [layout], the front
         * Voucher's [ticket] size, whether today's [goal] shows, how many of the
         * next Vouchers ([sources]) and whether with their [names] and today's
         * [counts] in their badges (rows too narrow for names can still be tall
         * enough for a count), and whether
         * the last seven Days show and how tall ([chart], 0 for none, or its
         * share of the height beside the sources in the split layout), and how
         * much larger than usual named sources are drawn ([scale], on a tall
         * widget). In a strip, the goal and the sources are [ring]s that far
         * across, [rowGap] apart, and the [streak] with the goal's where it fits:
         * under it in a tall strip, beside it in a flat one.
         * All sizes in dp.
         */
        internal data class Fit(
            val size: SizeF, val layout: Int, val ticket: SizeF, val goal: Boolean,
            val sources: Int, val names: Boolean, val chart: Float, val rowGap: Float = ROW_GAP,
            val scale: Float = 1f, val ring: Float = 0f, val streak: Boolean = false,
            val counts: Boolean = names,
        ) {
            val strip get() = layout == R.layout.widget_tall || layout == R.layout.widget_flat
            /** A strip too small for a whole Voucher: its stub alone, with the count, and no rings. */
            val token get() = strip && ring == 0f
        }

        private const val PAD = 14f      // the widget's padding
        private const val LIFT = 16f     // the stack's two Vouchers behind, 8 dp each: more than a 7 dp notch, so each shows whole
        private const val TICKET_MIN = 56f
        private const val DASHES = 15     // the dashes in a column's perforation, enough for its tallest Voucher (140 dp)
        private const val STUB_MIN = 36f  // a stub at least this wide where the body holds the arrow alone
        private const val GROUP_GAP = 8f // the least space between the stack, the goal, the sources, and the chart
        private const val GOAL_H = 14f
        private const val ROW_GAP = 7f   // between sources
        private const val NAMED_ROW = 15f
        private const val BARE_ROW = 9f
        private const val BADGE = 15f    // a named row's count badge, as tall as the row
        private const val CHART_MIN = 64f
        // The tall narrow column: from this height, a source's name over its bar
        // (a 15 dp line, 3 dp, a 5 dp bar), and the week on its side, its seven
        // rows from 12 dp each up to 30 (then more, past the groups' largest
        // gap), under 16 dp of labels.
        private const val TALL_FROM = 520f
        private const val TALL_ROW = 23f
        private const val TALL_LABELS = 16f
        private const val TALL_CHART_MIN = 7 * 12f + TALL_LABELS
        private const val TALL_CHART_MID = 7 * 30f + TALL_LABELS
        private const val GROUP_MOST = 45f
        private const val MAX_SCALE = 1.4f // named sources on a tall widget: 21 dp rows, 15 sp names
        // The split layout's fixed parts: the lift, gap_goal, the goal, gap_src, and the sources' padding.
        private const val SPLIT_FIXED = LIFT + 8 + GOAL_H + 10 + 6
        // Strips, for a widget narrower or shorter than 110 dp (voucher_widget.xml
        // lets it shrink to 40 dp, one cell, and some launchers go further
        // anyway): their padding, the least space
        // between parts (small enough that two parts never stand more than 48 dp
        // apart), the rings' largest, and the Voucher's short side at most.
        private const val STRIP_BELOW = 110f
        private const val STRIP_PAD = 8f
        private const val STRIP_GAP = 4f
        private const val RING_MAX = 40f
        private const val STRIP_TICKET = 44f
        // The sources the streak waits for before it shows in a strip.
        private const val STREAK_AFTER = 2
        /** Sizes a launcher gives that are smaller than this aren't drawn for. */
        private const val SIZE_MIN = 32f

        /**
         * The layout for a widget [w] x [h] dp. Wide and short, the stack sits
         * beside the goal and the sources; wide with some height (a 4x3), the
         * sources sit beside the week; otherwise everything is one column. In
         * one column the parts come in order while the height has room for
         * them: the stack, the goal, four sources, the week, then the rest of
         * the [have] sources (up to 10). The Voucher and the week then grow into
         * what's left, each up to a shape that still reads as one. Narrow and
         * at least [TALL_FROM] tall, the tall column takes over once it holds as
         * many sources: names over their bars and the week on its side.
         */
        internal fun fitFor(w: Float, h: Float, have: Int = 4): Fit {
            if (w < STRIP_BELOW || h < STRIP_BELOW) return stripFor(w, h, have)
            val size = SizeF(w, h)
            val cw = w - 2 * PAD; val ch = h - 2 * PAD
            val wide = cw >= 194
            // Side by side until the split layout has room, so a widget never
            // loses sources or its Voucher shrinks as it grows taller.
            if (wide && ch < 192) {
                val col = (cw - 12) * 0.48f
                // About as tall as the split layout's Voucher (at most 104 dp),
                // so the switch to it doesn't shrink the Voucher much; the stack
                // and its column centre in a taller widget, with at most 28 dp
                // clear above and below.
                val tw = (cw - 12) * 0.52f
                val th = minOf(ch - LIFT, maxOf(minOf(tw * 1.1f, 104f), ch - LIFT - 56f))
                val rows = ((th - 4 - GOAL_H) / (NAMED_ROW + 4)).toInt().coerceIn(0, 4)
                return Fit(size, R.layout.widget_side, SizeF(tw, th), true, rows, col >= 130, 0f, counts = true)
            }
            if (wide && ch >= 192 && ch < 302) {
                // The Voucher leaves the row beside the week at least four named
                // sources (74 dp) under the fixed parts, so names turn on width alone.
                val th = (ch - SPLIT_FIXED - 74f).coerceIn(64f, 104f)
                return Fit(size, R.layout.widget_split, SizeF(cw, th), true, 4, (cw - 12) * 0.53f >= 130, -1f, counts = true)
            }
            // A wide column comes after the split layout, so its Voucher starts
            // about as tall as the split's tallest, not at the smallest.
            val tmin = if (wide) 96f else TICKET_MIN
            var left = ch - tmin - LIFT
            val goal = left >= GROUP_GAP + GOAL_H
            if (goal) left -= GROUP_GAP + GOAL_H
            // Room for at least MIN_ROWS sources whatever the person has, so a
            // short list leaves blank rows rather than reshaping the widget.
            val cap = have.coerceIn(MIN_ROWS, MAX_ROWS)
            fun rows(row: Float, most: Int): Int {
                var n = 0; var l = left - GROUP_GAP
                while (n < most && l >= row + (if (n > 0) ROW_GAP else 0f)) { l -= row + if (n > 0) ROW_GAP else 0f; n++ }
                return n
            }
            // Rows count today's Vouchers in a badge, and name their sources where
            // the widget is wide enough, a named row's height once MIN_ROWS of
            // them fit, as many as bare rows get before the week, so a widget
            // growing taller never loses a source, its counts, or its names. The
            // week and the rows after it then come later than with bare rows.
            val counts = rows(NAMED_ROW, MIN_ROWS) >= MIN_ROWS
            val names = counts && cw >= 130
            val row = if (counts) NAMED_ROW else BARE_ROW
            // Sources only below the goal, so none comes and goes as the widget grows.
            var n = if (goal) rows(row, MIN_ROWS) else 0
            if (n > 0) left -= GROUP_GAP + n * row + (n - 1) * ROW_GAP
            val chart = n >= MIN_ROWS && left >= GROUP_GAP + 4 + CHART_MIN
            if (chart) left -= GROUP_GAP + 4 + CHART_MIN
            // More sources before a taller Voucher or week.
            while (chart && n < cap && left >= ROW_GAP + row) { left -= ROW_GAP + row; n++ }
            // The Voucher takes what's left (half of it beside the week) up to a
            // ticket's shape, then the week grows up to a chart's, then the Voucher
            // again; the gaps share the rest.
            val most = ticketMost(cw)
            var th = minOf(most, tmin + if (chart) left * 0.5f else left)
            left -= th - tmin
            var chartH = 0f
            if (chart) {
                val grow = minOf(left, minOf(160f, maxOf(cw * 0.6f, 110f)) - CHART_MIN)
                chartH = CHART_MIN + grow; left -= grow
                th += minOf(left, most - th).also { left -= it }
            }
            // Anything left now is a tall widget (a tablet's column) with the
            // Voucher and the week at their largest. Named sources grow, up to
            // MAX_SCALE as the width allows, with at most half of it; then the
            // week grows, up to half again as tall as it is wide, with most of
            // the rest. Narrower than about a quarter of its height, a widget
            // still has room after that, and the groups spread out evenly.
            var scale = 1f
            if (chart && left > 0) {
                if (names) {
                    val base = n * row + (n - 1) * ROW_GAP
                    scale = 1f + minOf(minOf(MAX_SCALE, cw / 150f) - 1f, left * 0.5f / base).coerceAtLeast(0f)
                    left -= (scale - 1f) * base
                }
                val grow = minOf(left * 0.6f, cw * 1.5f - chartH).coerceAtLeast(0f)
                chartH += grow; left -= grow
            }
            // Sources spread out (up to twice as far apart) before the groups do.
            val gap = ROW_GAP * scale
            val rowGap = if (n > 1) gap + minOf(gap, left * 0.5f / (n - 1)) else gap
            // The three groups' spacers share the rest; past [GROUP_MOST] a
            // group (few sources on a tablet's column), the week takes it.
            if (chart) chartH += (left - (rowGap - gap) * (n - 1).coerceAtLeast(0) - 3 * (GROUP_MOST - GROUP_GAP)).coerceAtLeast(0f)
            val column = Fit(size, R.layout.widget_column, SizeF(cw, th), goal, n, names, chartH, rowGap, scale, counts = counts)
            // Tall and narrow, the tall column once it holds every source this one
            // does, so none goes as the widget grows taller.
            if (!wide && h >= TALL_FROM) tallFor(size, cw, ch, have).takeIf { it.sources >= n }?.let { return it }
            return column
        }

        /**
         * How many dashes a Voucher [ticketH] dp tall has across its perforation,
         * as many 4 dp dashes as fit 4 dp apart between its 7 dp notches, with at
         * least 3 dp at each notch (the layouts give the gaps between dashes 1 dp
         * more than the two at the notches). A taller Voucher gets more dashes,
         * not wider gaps.
         */
        internal fun dashes(ticketH: Float): Int = ((ticketH - 2 * 7f - 2) / 8).toInt().coerceIn(1, DASHES)

        /** The column's largest Voucher at [cw] dp across: a ticket's shape, 80 to 140 dp tall. */
        private fun ticketMost(cw: Float) = maxOf(80f, minOf(140f, cw * 0.62f))

        /**
         * A tall narrow column, [TALL_FROM] dp or taller (a tablet's column one or
         * two cells wide): the column's parts in its order, with each source's
         * name over its bar and the week on its side, a row a Day, so the height
         * goes to what they show rather than to blank bands. The Voucher is the
         * column's largest. As many sources as fit, up to [have] (at least
         * MIN_ROWS); then the sources grow, up to MAX_SCALE as the width keeps
         * their names whole, with at most half of what's left; the week's rows
         * grow toward [TALL_CHART_MID]; then the rest goes between the sources
         * and the groups, each group's gap half again a row's, so the goal, the
         * sources, and the week read as three groups. Past [GROUP_MOST] a
         * group, the week takes what's left.
         */
        private fun tallFor(size: SizeF, cw: Float, ch: Float, have: Int): Fit {
            val th = ticketMost(cw)
            var left = ch - th - LIFT - 3 * GROUP_GAP - GOAL_H - TALL_CHART_MIN
            val cap = have.coerceIn(MIN_ROWS, MAX_ROWS)
            var n = 0
            while (n < cap && left >= TALL_ROW + (if (n > 0) ROW_GAP else 0f)) { left -= TALL_ROW + (if (n > 0) ROW_GAP else 0f); n++ }
            val base = n * TALL_ROW + (n - 1).coerceAtLeast(0) * ROW_GAP
            // Names stay whole at 11 sp in about 87 dp of the column a step.
            val scale = if (base <= 0f) 1f else 1f + minOf(minOf(MAX_SCALE, cw / 87f) - 1f, left * 0.5f / base).coerceAtLeast(0f)
            left -= (scale - 1f) * base
            var chartH = TALL_CHART_MIN
            fun chartGrow(to: Float) { val g = minOf(left * 0.6f, to - chartH).coerceAtLeast(0f); chartH += g; left -= g }
            chartGrow(TALL_CHART_MID)
            // What's left goes between the rows and into the three groups' gaps
            // (spacers that share it equally): each group's gap half again a
            // row's, and at least 10 dp, the week's spacer's least, while there's
            // room for it.
            val rows = (n - 1).coerceAtLeast(0)
            val flex = left + 3 * GROUP_GAP + rows * ROW_GAP * scale
            val group = (if (rows > 0) 1.5f * flex / (rows + 4.5f) else flex / 3)
                .coerceIn(minOf(10f, flex / 3), GROUP_MOST)
            val rowGap = if (rows > 0) minOf(group / 1.5f, (flex - 3 * group) / rows) else ROW_GAP * scale
            chartH += (flex - rows * rowGap - 3 * group).coerceAtLeast(0f)
            return Fit(size, R.layout.widget_column_tall, SizeF(cw, th), true, n, true, chartH, rowGap, scale)
        }

        /**
         * A widget narrower or shorter than 110 dp, down to one cell: a
         * strip along its longer side. One Voucher, upright in a tall strip,
         * twice as long as it is wide (and in a flat strip at least 80 dp long,
         * so its stub holds the count; a box with less room than that stands
         * it upright), then today's goal and as many of the [have] sources as
         * fit, each a ring with its count inside. The parts spread evenly along
         * the strip, the first and last at its ends. Too small for a Voucher
         * 24 dp wide, the stub alone (a [Fit.token]).
         */
        internal fun stripFor(w: Float, h: Float, have: Int): Fit {
            val tall = h >= w || w - 2 * STRIP_PAD < 80
            val across = (if (tall) w else h) - 2 * STRIP_PAD
            val along = (if (tall) h else w) - 2 * STRIP_PAD
            val short = minOf(across, STRIP_TICKET, along / 2)
            if (short < 24) {
                val side = minOf(across, along, STRIP_TICKET)
                return Fit(SizeF(w, h), if (tall) R.layout.widget_tall else R.layout.widget_flat, SizeF(side, side), false, 0, false, 0f, rowGap = 0f, ring = 0f)
            }
            val long = if (tall) 2 * short else maxOf(2 * short, 80f)
            val ring = minOf(across, RING_MAX)
            var left = along - long
            val goal = left >= STRIP_GAP + ring
            if (goal) left -= STRIP_GAP + ring
            fun sources(room: Float) = if (goal && room >= 0) minOf(have, MAX_ROWS, (room / (STRIP_GAP + ring)).toInt()) else 0
            // The streak under the goal (or beside it in a flat strip) while
            // STREAK_AFTER sources still fit, or all of them if there are fewer.
            val label = streakSize(tall, across, ring).along
            val streak = goal && left >= label && sources(left - label) >= minOf(STREAK_AFTER, have)
            val n = sources(if (streak) left - label else left)
            val parts = 1 + (if (goal) 1 else 0) + n
            // Short of the room by a dp for every part: each part and its margin
            // round to pixels by under a pixel together, so at any density of
            // 1 or more they can't overflow it.
            val spare = along - long - (parts - 1) * ring - parts - (if (streak) label else 0f)
            return Fit(SizeF(w, h), if (tall) R.layout.widget_tall else R.layout.widget_flat,
                if (tall) SizeF(short, long) else SizeF(long, short),
                goal, n, false, 0f, rowGap = if (parts > 1) floor(spare / (parts - 1)) else 0f, ring = ring, streak = streak)
        }

        /** How many sources [d] has to show: as many blank ones as Voucher ships with when not connected. */
        internal fun sourcesIn(d: Decision) = if (d.status == null) BLANK_SOURCES else progress(d).size
        private const val BLANK_SOURCES = 6
        private const val MIN_ROWS = 4
        private const val GOAL_ROW = 15   // goal segments a row; two rows hold the largest Daily goal, 30
        private const val MAX_ROWS = 10   // the column layout's src0..9
        private const val NAME_W = 64f    // a source's name, its bar, and its text, as in the layouts
        private const val BAR_H = 5f
        private const val NAME_SP = 11f

        /** Drawn when a launcher doesn't say a widget's size: Android draws the
         *  closest of these that fits (at most 16). */
        internal val FALLBACK: List<SizeF> = listOf(
            110 to 110, 110 to 185, 110 to 245, 110 to 340, 170 to 165, 170 to 240, 170 to 330, 250 to 110,
            250 to 150, 330 to 110, 330 to 150, 250 to 190, 250 to 230, 320 to 230, 250 to 330, 250 to 420,
        ).map { (w, h) -> SizeF(w.toFloat(), h.toFloat()) }

        fun updateAll(ctx: Context, d: Decision) {
            val manager = AppWidgetManager.getInstance(ctx)
            val ids = manager.getAppWidgetIds(ComponentName(ctx, VoucherWidget::class.java))
            for (id in ids) {
                // The launcher's sizes for this widget (portrait and landscape).
                val sizes = manager.getAppWidgetOptions(id)
                    .getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES, SizeF::class.java)
                    ?.filter { it.width >= SIZE_MIN && it.height >= SIZE_MIN }?.distinct()?.take(16)?.takeIf { it.isNotEmpty() } ?: FALLBACK
                // One week for every size, so a fetch landing mid-loop can't split them.
                val week = Week.days(ctx)
                manager.updateAppWidget(id, RemoteViews(sizes.associateWith { build(ctx, d, fitFor(it.width, it.height, sourcesIn(d)), week) }))
            }
        }

        /** How the front Voucher looks and what it says in one state. */
        private class Look(
            val fill: Int, val ink: Int, val deep: List<Int>,
            val text: String, val short: String, val icon: Int = 0, val arrow: Boolean = false,
            val tiny: String = short,
            val tear: Boolean = false, val time: String? = null, val endsAt: Long = 0, val stubIcon: Int = 0,
        )

        private val GREEN_DEEP = listOf(VoucherColors.VOUCHER_DEEP, VoucherColors.VOUCHER_DEEPER)
        private val GOLD_DEEP = listOf(VoucherColors.GOAL_DEEP, VoucherColors.GOAL_DEEPER)
        private val NIGHT_DEEP = listOf(VoucherColors.NIGHT_STACK_1, VoucherColors.NIGHT_STACK_2)

        private fun look(d: Decision, hm: (Long) -> String): Look {
            val full = d.bankLimit > 0 && d.bank >= d.bankLimit
            return when {
                d.status == null -> Look(VoucherColors.RAISED, VoucherColors.MUTED, emptyList(),
                    "Not connected", "Open", stubIcon = R.drawable.ic_voucher)
                d.curfew -> Look(VoucherColors.NIGHT_VOUCHER, VoucherColors.NIGHT_INK, NIGHT_DEEP,
                    "opens ${d.curfewEnd.take(5)}", d.curfewEnd.take(5), icon = R.drawable.widget_moon)
                d.unlockEndsAt != null -> {
                    val left = (d.unlockEndsAt - System.currentTimeMillis() / 1000).coerceAtLeast(0)
                    // The torn Voucher, in use: the wash card alone, the Bank's count still on its stub.
                    // [time] is the countdown as it reads now, for sizing; the Chronometer ticks it down.
                    Look(VoucherColors.VOUCHER_WASH, VoucherColors.VOUCHER, emptyList(),
                        "locks ${hm(d.unlockEndsAt)}", "", time = DateUtils.formatElapsedTime(left), endsAt = d.unlockEndsAt)
                }
                full -> Look(VoucherColors.GOAL, VoucherColors.VOUCHER_ON, GOLD_DEEP, "Bank full", "Full", arrow = true, tear = true)
                d.bank == 0 -> {
                    val next = closest(d)
                    Look(VoucherColors.RAISED, VoucherColors.MUTED, emptyList(),
                        next?.let { "${it.first} ${it.second} min" } ?: "No Vouchers", next?.let { "${it.second} min" } ?: "None",
                        tiny = next?.let { "${it.second}m" } ?: "None")
                }
                else -> Look(VoucherColors.VOUCHER, VoucherColors.VOUCHER_ON, GREEN_DEEP, "Unlock", "Unlock", arrow = true, tear = true)
            }
        }

        private fun RemoteViews.show(id: Int, shown: Boolean) = setViewVisibility(id, if (shown) View.VISIBLE else View.GONE)
        private fun RemoteViews.tint(id: Int, color: Int) = setColorStateList(id, "setImageTintList", ColorStateList.valueOf(color))
        private fun RemoteViews.sp(id: Int, size: Float) = setTextViewTextSize(id, TypedValue.COMPLEX_UNIT_SP, size)
        private fun id(ctx: Context, name: String) = ctx.resources.getIdentifier(name, "id", ctx.packageName)

        /** [color] at [alpha] over the widget's background, as an opaque colour. */
        private fun over(color: Int, alpha: Float, bg: Int): Int {
            fun ch(shift: Int) = (((color shr shift) and 0xFF) * alpha + ((bg shr shift) and 0xFF) * (1 - alpha)).roundToInt()
            return (0xFF shl 24) or (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
        }

        internal fun build(ctx: Context, d: Decision, fit: Fit, week: List<Week.Day> = Week.cached): RemoteViews {
            val v = RemoteViews(ctx.packageName, fit.layout)
            val zone = runCatching { ZoneId.of(d.status?.optJSONObject("settings")?.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
            fun hm(unix: Long) = Instant.ofEpochSecond(unix).atZone(zone).toLocalTime().toString().take(5)
            val l = look(d, ::hm)
            val surface = if (d.curfew) VoucherColors.NIGHT_BG else VoucherColors.SURFACE
            v.setColorStateList(R.id.root, "setBackgroundTintList", ColorStateList.valueOf(surface))
            stack(ctx, v, d, fit, l, surface)
            if (fit.strip) {
                ringGoal(v, d, fit)
                ringSources(ctx, v, d, fit, surface)
            } else {
                goal(ctx, v, d, fit, surface)
                sources(ctx, v, d, fit, surface)
                v.show(R.id.gap_src, fit.sources > 0)
                chart(ctx, v, d, fit, surface, week)
            }

            val open = PendingIntent.getActivity(ctx, 0, Intent(ctx, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
            v.setOnClickPendingIntent(R.id.root, open)
            v.setOnClickPendingIntent(R.id.stub, open)
            v.setOnClickPendingIntent(R.id.tear, if (l.tear) Surfaces.tearIntent(ctx) else open)
            // A column's perforation tears too, so a narrow body beside a wide
            // stub keeps a full-size target.
            if (!fit.strip) v.setOnClickPendingIntent(R.id.perforation, if (l.tear) Surfaces.tearIntent(ctx) else open)
            return v
        }

        /** Whether a column's Voucher body with an arrow, [body] x [bodyH] dp,
         *  holds [l]'s words at 9 sp beside it, as [stack] sizes them (no Look
         *  has both an arrow and an icon). */
        private fun wordsFit(l: Look, body: Float, bodyH: Float): Boolean {
            val room = body - 12 - 17
            return listOf(if (body < 120) l.short else l.text, l.short, l.tiny)
                .any { minOf(15f, bodyH * 0.2f, room / (0.66f * it.length.coerceAtLeast(1))) >= 9f }
        }

        /** The stack of Vouchers: as many behind the front one as the Bank holds,
         *  up to two. A strip has room for the front one only. */
        private fun stack(ctx: Context, v: RemoteViews, d: Decision, fit: Fit, l: Look, surface: Int) {
            val upright = fit.layout == R.layout.widget_tall
            if (fit.strip) {
                v.setViewLayoutWidth(R.id.stack, fit.ticket.width, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutHeight(R.id.stack, fit.ticket.height, TypedValue.COMPLEX_UNIT_DIP)
                // As many dashes as fit 3 dp apart across the perforation.
                val across = (if (upright) fit.ticket.width else fit.ticket.height) - 16
                val most = if (upright) 5 else 7
                val dashes = ((across + 3) / 7).toInt().coerceIn(1, most)
                for (n in 0 until most) v.show(id(ctx, "dashbox$n"), n < dashes)
                v.show(R.id.perforation, !fit.token)
                v.show(R.id.tear, !fit.token)
            } else {
                v.setViewLayoutHeight(R.id.stack, fit.ticket.height + LIFT, TypedValue.COMPLEX_UNIT_DIP)
                // As many dashes as fit 4 dp apart, so a taller Voucher gets more
                // of them rather than wider gaps.
                val dashes = dashes(fit.ticket.height)
                for (n in 0 until DASHES) v.show(id(ctx, "dash$n"), n < dashes)
                for (n in 1 until DASHES) v.show(id(ctx, "dashgap$n"), n < dashes)
            }
            if (fit.layout == R.layout.widget_side) v.setViewLayoutHeight(R.id.sidecol, fit.ticket.height + LIFT, TypedValue.COMPLEX_UNIT_DIP)
            val behind = if (l.deep.isEmpty() || fit.strip) 0 else (d.bank - 1).coerceIn(0, 2)
            // Each notch is painted in what shows through it: the Voucher behind, or the widget.
            fun behindOf(k: Int) = if (behind > k) l.deep[k] else surface

            // The stub and the body side by side, or in an upright Voucher one above the other.
            val size = fit.ticket
            val split = (size.width - 14) * 0.36f
            // Where the body would hold the arrow alone, the stub takes at least
            // STUB_MIN of it, so a narrow Voucher's count isn't a footnote.
            // The body keeps its share while it shows words or the countdown.
            val wider = !fit.strip && l.arrow && l.time == null && !wordsFit(l, (size.width - 14) - split, size.height)
            val stub = if (upright || fit.token) size.width else if (wider) maxOf(split, STUB_MIN) else split
            if (!fit.strip) {
                v.setViewLayoutWidth(R.id.stub, stub, TypedValue.COMPLEX_UNIT_DIP)
                v.show(R.id.layer1, behind >= 1)
                v.show(R.id.layer2, behind >= 2)
                // The Vouchers behind are narrower each side, by less in a narrow
                // widget so their notches stay clear of their rounded corners.
                // Two insets and a 16 dp corner stay clear of the notch on either
                // side, so the narrower of the stub and the body sets them.
                val inset = ((minOf(stub, size.width - 14 - stub) - 17) / 2).coerceIn(2f, 10f)
                for (k in 1..2) {
                    val bg = id(ctx, "layer${k}_bg")
                    v.setViewLayoutMargin(bg, RemoteViews.MARGIN_START, inset * k, TypedValue.COMPLEX_UNIT_DIP)
                    v.setViewLayoutMargin(bg, RemoteViews.MARGIN_END, inset * k, TypedValue.COMPLEX_UNIT_DIP)
                    v.tint(bg, l.deep.getOrElse(k - 1) { surface })
                    v.tint(id(ctx, "layer${k}_notch"), behindOf(k))
                    v.setViewLayoutWidth(id(ctx, "layer${k}_lead"), stub, TypedValue.COMPLEX_UNIT_DIP)
                    // The tear line runs through the Vouchers behind too, as on Today:
                    // each one's first hole shows in the notch of the one in front.
                    v.show(id(ctx, "hole$k"), behind >= k)
                    v.tint(id(ctx, "hole$k"), surface)
                }
            }
            v.tint(R.id.ticket_bg, l.fill)
            v.tint(R.id.notch_top, behindOf(0))
            v.tint(R.id.notch_bottom, surface)
            // The tear line is a row of holes, as on Today: the widget shows through, in every state.
            for (n in 0 until (if (upright) 5 else if (fit.strip) 7 else DASHES)) v.tint(id(ctx, "dash$n"), surface)
            // Type in a strip's small fixed Voucher is sized in dp, as the rings'
            // counts are, so a large system font can't push it out.
            fun type(id: Int, s: Float) = v.setTextViewTextSize(id, if (fit.strip) TypedValue.COMPLEX_UNIT_DIP else TypedValue.COMPLEX_UNIT_SP, s)

            val stubH = if (fit.token) size.height else if (upright) (size.height - 14) * 0.45f else size.height
            val body = if (upright) size.width else size.width - 14 - stub
            val bodyH = if (upright) (size.height - 14) * 0.55f else size.height
            // The count fits its stub: the widest it can be is two digits, so size
            // for those. A short stub leaves out the Bank's limit for a larger count.
            val digits = maxOf(2, d.bank.toString().length)
            val wide = (stub - 6) / (0.62f * digits)
            // In a strip, the limit only where it fits under the count (lines
            // about 1.35 em tall, its digits 0.6 em wide).
            val small = minOf(stubH * 0.5f, wide)
            val unitSp = maxOf(10f, small * 0.3f)
            val unit = d.bankLimit > 0 && (!fit.strip ||
                (stubH >= 1.35f * (small + unitSp) + 2 && stub - 6 >= 0.6f * unitSp * (1 + d.bankLimit.toString().length)))
            val big = if (unit || !fit.strip) small else minOf(stubH * 0.7f, wide)
            v.show(R.id.count, l.stubIcon == 0)
            v.show(R.id.unit, l.stubIcon == 0 && unit)
            v.show(R.id.stub_icon, l.stubIcon != 0)
            v.setTextViewText(R.id.count, d.bank.toString())
            v.setTextViewText(R.id.unit, "/${d.bankLimit}")
            v.setTextColor(R.id.count, l.ink)
            v.setTextColor(R.id.unit, l.ink)
            type(R.id.count, big)
            type(R.id.unit, maxOf(10f, big * 0.3f))
            if (l.stubIcon != 0) {
                v.setImageViewResource(R.id.stub_icon, l.stubIcon)
                v.tint(R.id.stub_icon, l.ink)
                val s = if (fit.strip) minOf(stubH * 0.6f, stub - 8) else minOf(size.height * 0.34f, stub - 12)
                v.setViewLayoutWidth(R.id.stub_icon, s, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutHeight(R.id.stub_icon, s, TypedValue.COMPLEX_UNIT_DIP)
            }
            v.setContentDescription(R.id.stub, when {
                d.status == null -> "Voucher is not connected. Open Voucher"
                else -> "${d.bank} of ${d.bankLimit} Vouchers in the Bank. Open Voucher"
            })
            // A token has no body.
            if (fit.token) return

            // The body: the time left during an Unlock, otherwise a word or two:
            // the short form in a narrow Voucher, the tiniest where that won't read.
            // As large as fits beside the icons, at about 0.66 em a character
            // (bold Space Grotesk runs up to 0.63).
            // An upright Voucher's body is too narrow for words beside the arrow
            // or the icon, so they speak for it alone.
            val room = if (upright) body - 6 else body - 12 - (if (l.icon != 0 && body >= 90) 22 else 0) - (if (l.arrow) 17 else 0)
            fun spFor(w: String) = minOf(15f, bodyH * (if (fit.strip) 0.4f else 0.2f), room / (0.66f * w.length.coerceAtLeast(1)))
            val words = listOf(if (body < 120) l.short else l.text, l.short, l.tiny).firstOrNull { spFor(it) >= 9f } ?: l.tiny
            val textSp = spFor(words)
            // Words show when they read at 9 sp; smaller, the arrow or the icon
            // speaks for them, and with neither, the words at any size, so the
            // body is never blank.
            val text = l.time == null && words.isNotEmpty() && (if (upright) !l.arrow && l.icon == 0 else textSp >= 9f || (!l.arrow && l.icon == 0))
            v.show(R.id.tear_time, l.time != null)
            v.show(R.id.tear_text, text)
            v.show(R.id.tear_icon, l.icon != 0 && ((body >= 90 && !upright) || (l.time == null && !text)))
            v.show(R.id.tear_arrow, l.arrow)
            // In a flat strip the arrow centres in the body when it stands alone.
            if (fit.layout == R.layout.widget_flat) v.setViewLayoutMargin(R.id.tear_arrow, RemoteViews.MARGIN_START, if (text) 4f else 0f, TypedValue.COMPLEX_UNIT_DIP)
            v.setTextViewText(R.id.tear_text, words)
            v.setTextColor(R.id.tear_text, l.ink)
            type(R.id.tear_text, textSp)
            if (l.icon != 0) {
                v.setImageViewResource(R.id.tear_icon, l.icon)
                v.tint(R.id.tear_icon, l.ink)
            }
            v.tint(R.id.tear_arrow, l.ink)
            l.time?.let {
                // A Chronometer counting down to the Unlock's end, so it ticks every
                // second on its own, as the notification's does, instead of moving
                // only when the Enforcer next redraws the widget. Its base is on the
                // elapsed-realtime clock. The Enforcer's pass a second after the end
                // redraws the widget locked, so it never reads below zero for long.
                val left = l.endsAt * 1000 - System.currentTimeMillis()
                v.setChronometer(R.id.tear_time, SystemClock.elapsedRealtime() + left, null, left > 0)
                v.setChronometerCountDown(R.id.tear_time, true)
                v.setTextColor(R.id.tear_time, l.ink)
                type(R.id.tear_time, minOf(bodyH * 0.32f, (body - if (upright) 8 else 14) / (0.6f * it.length + 0.2f)))
            }
            v.setContentDescription(R.id.tear, when {
                l.time != null -> "Unlocked, ${l.text}"
                l.tear -> "Tear a Voucher to Unlock"
                else -> l.text
            })
        }

        /** Today's goal, one gold segment per Voucher it asks for (two rows
         *  above 12, up to 15 a row), or a ring with the count where the
         *  segments would be slivers; then the streak. Not connected, twelve grey
         *  segments and no streak. Every colour is set in every state: a launcher
         *  may apply this onto the views of the last update. */
        private fun goal(ctx: Context, v: RemoteViews, d: Decision, fit: Fit, surface: Int) {
            v.show(R.id.goalrow, fit.goal)
            v.show(R.id.gap_goal, fit.goal)
            if (!fit.goal) return
            val blank = d.status == null
            val gold = if (blank) VoucherColors.LINE_STRONG else VoucherColors.GOAL
            v.tint(R.id.star, gold)
            v.tint(R.id.flame, gold)
            v.setTextColor(R.id.streak, if (blank) VoucherColors.FAINT else VoucherColors.GOAL)
            val streak = if (blank) "–" else d.streak.toString()
            v.setTextViewText(R.id.streak, streak)
            v.setContentDescription(R.id.goalrow, if (blank) "Today's goal shows once Voucher is connected" else "Today ${d.earned} of ${d.goal}. ${d.streak} day streak")

            // Counterfoil allows Daily goals up to 100; past the 30 segments, the ring.
            val target = if (blank) 12 else d.goal.coerceAtLeast(0)
            val rows = if (target > 12) 2 else 1
            val perRow = ceil(target / rows.toFloat()).toInt()
            val gap = if (perRow > 8) 2f else 3f
            // The segments' share of the row: less the star, flame, streak, and margins.
            val row = if (fit.layout == R.layout.widget_side) (fit.size.width - 2 * PAD - 12) * 0.48f else fit.size.width - 2 * PAD
            // The streak's bold digits are up to 0.66 em of 12 sp, about 8 dp each.
            val room = row - 13 - 16 - 13 - 3 - 8 * streak.length
            // Where segments would be under 3 dp, or more than there are, a ring
            // takes the star's place and the count sits beside it.
            val ring = target > 0 && (target > 2 * GOAL_ROW || (room - (perRow - 1) * gap) / perRow < 3f)
            v.show(R.id.segments, target > 0)
            v.show(R.id.star, !ring)
            v.show(R.id.goalring, ring)
            v.show(R.id.segrow0, !ring)
            v.show(R.id.segrow1, !ring && rows == 2)
            v.show(R.id.goalcount, ring && !blank)
            // Beside the ring the count takes some of the margins, for a long streak.
            for (side in listOf(RemoteViews.MARGIN_START, RemoteViews.MARGIN_END)) v.setViewLayoutMargin(R.id.segments, side, if (ring) 5f else 8f, TypedValue.COMPLEX_UNIT_DIP)
            if (target == 0) return
            val done = if (blank) 0 else d.earned
            val track = if (blank) VoucherColors.LINE else VoucherColors.GOAL_TRACK
            if (ring) {
                v.setProgressBar(R.id.goalring, 1000, (1000 * done / target).coerceIn(0, 1000), false)
                v.setColorStateList(R.id.goalring, "setProgressTintList", ColorStateList.valueOf(VoucherColors.GOAL))
                v.setColorStateList(R.id.goalring, "setProgressBackgroundTintList", ColorStateList.valueOf(track))
                if (!blank) {
                    val of = "/$target"
                    val count = SpannableString("$done$of").apply {
                        val from = length - of.length
                        setSpan(RelativeSizeSpan(0.72f), from, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        setSpan(ForegroundColorSpan(over(VoucherColors.GOAL, 0.7f, surface)), from, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    }
                    v.setTextViewText(R.id.goalcount, count)
                    // JetBrains Mono at 0.6 em a character; the denominator at 0.72 of that.
                    val ems = 0.6f * ("$done".length + 0.72f * of.length)
                    v.sp(R.id.goalcount, minOf(11f, (room + 5) / ems))
                }
                return
            }
            for (i in 0 until 2 * GOAL_ROW) {
                val seg = id(ctx, "seg$i")
                val r = i / GOAL_ROW; val c = i % GOAL_ROW
                val n = r * perRow + c
                if (r >= rows || c >= perRow) { v.setViewVisibility(seg, View.GONE); continue }
                v.setViewVisibility(seg, if (n >= target) View.INVISIBLE else View.VISIBLE)
                v.tint(seg, if (n < done) VoucherColors.GOAL else track)
                v.setViewLayoutHeight(seg, if (rows == 1) 8f else 5f, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutMargin(seg, RemoteViews.MARGIN_END, if (c == perRow - 1) 0f else gap, TypedValue.COMPLEX_UNIT_DIP)
            }
        }

        /** The sources closest to their next Voucher, or blank rows when not
         *  connected. Rows the size reserves beyond the person's sources stay
         *  blank, at the same height as a filled one. Each row leads with a
         *  badge in the source's color counting the Vouchers it earned today,
         *  as on Today, so a bar that keeps refilling still shows how often it
         *  filled; none yet is a faint tile. Rows too short for a number
         *  ([Fit.counts] off) keep a plain square. */
        private fun sources(ctx: Context, v: RemoteViews, d: Decision, fit: Fit, surface: Int) {
            val bars = if (d.status == null) List(BLANK_SOURCES) { Bar("", 0, VoucherColors.LINE_STRONG, 0) } else progress(d)
            val badge = if (fit.counts) BADGE * fit.scale else BARE_ROW
            val shown = minOf(fit.sources, bars.size)
            val tall = fit.layout == R.layout.widget_column_tall
            val column = fit.layout == R.layout.widget_column || tall
            val inLayout = if (column) MAX_ROWS else MIN_ROWS
            for (i in 0 until inLayout) {
                val row = id(ctx, "src$i")
                v.setViewVisibility(row, if (i < shown) View.VISIBLE else if (i < fit.sources) View.INVISIBLE else View.GONE)
                id(ctx, "src${i}_gap").takeIf { it != 0 }?.let { v.show(it, i + 1 < fit.sources) }
                if (i > 0 && column) v.setViewLayoutMargin(row, RemoteViews.MARGIN_TOP, fit.rowGap, TypedValue.COMPLEX_UNIT_DIP)
                val b = bars.getOrNull(i)
                val name = id(ctx, "src${i}_name")
                v.setViewVisibility(name, if (!fit.names) View.GONE else if (b == null || b.name.isEmpty()) View.INVISIBLE else View.VISIBLE)
                // Larger on a tall widget, and back to the layout's sizes otherwise.
                // In the tall narrow column the name takes the line beside the
                // badge, and the bar the column's width under it.
                if (!tall) v.setViewLayoutWidth(name, NAME_W * fit.scale, TypedValue.COMPLEX_UNIT_DIP)
                v.sp(name, NAME_SP * fit.scale)
                val fill = id(ctx, "src${i}_fill")
                v.setViewLayoutHeight(fill, BAR_H * fit.scale, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutMargin(name, RemoteViews.MARGIN_START, 6 * fit.scale, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutMargin(fill, if (tall) RemoteViews.MARGIN_TOP else RemoteViews.MARGIN_START, (if (tall) 3 else 6) * fit.scale, TypedValue.COMPLEX_UNIT_DIP)
                v.setContentDescription(row, b?.name?.takeIf { it.isNotEmpty() }?.let {
                    "$it, ${b.earned} ${if (b.earned == 1) "Voucher" else "Vouchers"} today, ${b.percent}% of the way to the next"
                })
                // Every row, blank ones too: the badge sets a bare row's height, so
                // a blank row left at the layout's 15 dp would outgrow the 9 dp fitFor budgets.
                val sq = id(ctx, "src${i}_badge")
                v.setViewLayoutWidth(sq, badge, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutHeight(sq, badge, TypedValue.COMPLEX_UNIT_DIP)
                if (b == null) continue
                v.setTextViewText(name, b.name)
                val counted = fit.counts && b.name.isNotEmpty()
                val none = counted && b.earned == 0
                v.setColorStateList(sq, "setBackgroundTintList", ColorStateList.valueOf(if (none) over(b.color, 0.18f, surface) else b.color))
                v.setTextViewText(sq, if (counted) b.earned.toString() else "")
                v.setTextColor(sq, if (none) VoucherColors.MUTED else VoucherColors.SOURCE_ON)
                // In dp, not sp: the square is a fixed size, so a large system font
                // would push sp digits out of it. Three digits a size smaller to fit.
                v.setTextViewTextSize(sq, TypedValue.COMPLEX_UNIT_DIP, (if (b.earned >= 100) 7f else 9f) * fit.scale)
                v.setProgressBar(fill, 100, b.percent, false)
                v.setColorStateList(fill, "setProgressTintList", ColorStateList.valueOf(b.color))
            }
        }

        /** A strip's streak: the [flame] and the largest [count], and how far
         *  it reaches [along] the strip past the goal's ring, in dp. The count is
         *  up to the rings' counts' size and at least 12 dp, the flame over it:
         *  under the ring in a tall strip (2 dp, the flame, 1 dp, a line 1.3 em
         *  tall, Space Grotesk's), beside it in a flat one (3 dp, then a column
         *  [wide] enough for three digits at 0.66 em, the bold digits' widest),
         *  smaller there where the strip's height caps it, with 1 dp to spare
         *  for rounding to pixels. Under 30 dp across, the flame is 8 dp. */
        private class Streak(val flame: Float, val count: Float, val wide: Float, val along: Float)

        private fun streakSize(tall: Boolean, across: Float, ring: Float): Streak {
            val most = maxOf(12f, ring * 0.36f)
            val flame = if (across < 30) 8f else maxOf(10f, ring * 0.3f)
            return if (tall) Streak(flame, most, across, 2 + flame + 1 + ceil(1.3f * most))
            else ceil(0.66f * 3 * most).let { Streak(flame, minOf(most, (across - flame - 2) / 1.3f), it, 3 + it) }
        }

        /** [id] a [ring] across, [gap] after the part before it along the strip. */
        private fun RemoteViews.ringAt(id: Int, fit: Fit) {
            setViewLayoutWidth(id, fit.ring, TypedValue.COMPLEX_UNIT_DIP)
            setViewLayoutHeight(id, fit.ring, TypedValue.COMPLEX_UNIT_DIP)
            val before = if (fit.layout == R.layout.widget_tall) RemoteViews.MARGIN_TOP else RemoteViews.MARGIN_START
            setViewLayoutMargin(id, before, fit.rowGap, TypedValue.COMPLEX_UNIT_DIP)
        }

        /** A count as large as fits inside a [ring] dp across, in dp like the badge's. */
        private fun RemoteViews.ringCount(id: Int, ring: Float, text: String, color: Int) {
            setTextViewText(id, text)
            setTextColor(id, color)
            // JetBrains Mono at 0.6 em a character, within the ring's hole (0.71 of it across).
            setTextViewTextSize(id, TypedValue.COMPLEX_UNIT_DIP, minOf(ring * 0.36f, ring * 0.62f / (0.6f * text.length.coerceAtLeast(1))))
        }

        /** A strip's goal: a gold ring that fills as today's Vouchers reach the
         *  Daily goal, today's count inside. Not connected, a grey ring and a dash. */
        private fun ringGoal(v: RemoteViews, d: Decision, fit: Fit) {
            v.show(R.id.goalrow, fit.goal)
            if (!fit.goal) return
            v.setViewLayoutWidth(R.id.goalbox, fit.ring, TypedValue.COMPLEX_UNIT_DIP)
            v.setViewLayoutHeight(R.id.goalbox, fit.ring, TypedValue.COMPLEX_UNIT_DIP)
            v.setViewLayoutMargin(R.id.goalrow, if (fit.layout == R.layout.widget_tall) RemoteViews.MARGIN_TOP else RemoteViews.MARGIN_START, fit.rowGap, TypedValue.COMPLEX_UNIT_DIP)
            val blank = d.status == null
            // The streak as the column draws it: a gold flame and count, gray and a dash when not connected.
            v.show(R.id.streakbox, fit.streak)
            if (fit.streak) {
                val streak = if (blank) "–" else d.streak.toString()
                v.tint(R.id.flame, if (blank) VoucherColors.LINE_STRONG else VoucherColors.GOAL)
                v.setTextViewText(R.id.streak, streak)
                v.setTextColor(R.id.streak, if (blank) VoucherColors.FAINT else VoucherColors.GOAL)
                // In dp like the rings' counts, as large as fits under the flame.
                val tall = fit.layout == R.layout.widget_tall
                val size = streakSize(tall, (if (tall) fit.size.width else fit.size.height) - 2 * STRIP_PAD, fit.ring)
                v.setViewLayoutWidth(R.id.flame, size.flame, TypedValue.COMPLEX_UNIT_DIP)
                v.setViewLayoutHeight(R.id.flame, size.flame, TypedValue.COMPLEX_UNIT_DIP)
                if (!tall) v.setViewLayoutWidth(R.id.streakbox, size.wide, TypedValue.COMPLEX_UNIT_DIP)
                v.setTextViewTextSize(R.id.streak, TypedValue.COMPLEX_UNIT_DIP, minOf(size.count, size.wide / (0.66f * streak.length)))
            }
            val target = d.goal.coerceAtLeast(0)
            v.setProgressBar(R.id.goalring, 1000, if (blank || target == 0) 0 else (1000 * d.earned / target).coerceIn(0, 1000), false)
            v.setColorStateList(R.id.goalring, "setProgressTintList", ColorStateList.valueOf(VoucherColors.GOAL))
            v.setColorStateList(R.id.goalring, "setProgressBackgroundTintList", ColorStateList.valueOf(if (blank) VoucherColors.LINE else VoucherColors.GOAL_TRACK))
            v.ringCount(R.id.goalcount, fit.ring, if (blank) "–" else d.earned.toString(), if (blank) VoucherColors.FAINT else VoucherColors.GOAL)
            v.setContentDescription(R.id.goalrow, if (blank) "Today's goal shows once Voucher is connected" else "Today ${d.earned} of ${d.goal}. ${d.streak} day streak")
        }

        /** A strip's sources closest to their next Voucher: each a ring in its
         *  color that fills toward the next, the Vouchers it earned today inside,
         *  as the badge counts them. Not connected, grey rings. */
        private fun ringSources(ctx: Context, v: RemoteViews, d: Decision, fit: Fit, surface: Int) {
            val bars = if (d.status == null) List(BLANK_SOURCES) { Bar("", 0, VoucherColors.LINE_STRONG, 0) } else progress(d)
            for (i in 0 until MAX_ROWS) {
                val row = id(ctx, "src$i")
                val b = bars.getOrNull(i)
                v.show(row, i < fit.sources && b != null)
                if (i >= fit.sources || b == null) continue
                v.ringAt(row, fit)
                val fill = id(ctx, "src${i}_fill")
                v.setProgressBar(fill, 100, b.percent, false)
                v.setColorStateList(fill, "setProgressTintList", ColorStateList.valueOf(b.color))
                v.setColorStateList(fill, "setProgressBackgroundTintList", ColorStateList.valueOf(over(b.color, 0.25f, surface)))
                val named = b.name.isNotEmpty()
                v.ringCount(id(ctx, "src${i}_badge"), fit.ring, if (named) b.earned.toString() else "", if (b.earned == 0) VoucherColors.MUTED else VoucherColors.INK)
                v.setContentDescription(row, if (!named) null else
                    "${b.name}, ${b.earned} ${if (b.earned == 1) "Voucher" else "Vouchers"} today, ${b.percent}% of the way to the next")
            }
        }

        /** The last seven Days: Vouchers earned (green) and spent on
         *  Unlocks (salmon), over gridlines at 0, a quarter, half, three quarters,
         *  and the top, which is the highest bar rounded up to a multiple of 4.
         *  Not connected, or before the first fetch, the gridlines and the days
         *  with no bars or numbers. */
        private fun chart(ctx: Context, v: RemoteViews, d: Decision, fit: Fit, surface: Int, week: List<Week.Day>) {
            v.show(R.id.chart, fit.chart != 0f)
            v.show(R.id.gap_chart, fit.chart != 0f)
            if (fit.chart == 0f) return
            val blank = d.status == null || week.isEmpty()
            val days = if (blank) {
                val today = runCatching { LocalDate.parse(d.day) }.getOrElse { LocalDate.now() }
                List(7) { Week.Day(today.minusDays(6L - it), 0, 0) }
            } else week.takeLast(7)
            if (fit.chart > 0) v.setViewLayoutHeight(R.id.chart, fit.chart, TypedValue.COMPLEX_UNIT_DIP)
            val peak = days.maxOf { maxOf(it.earned, it.spent) }
            val step = maxOf(1, ceil(peak / 4f).toInt())
            for (k in 0 until 5) v.setTextViewText(id(ctx, "grid$k"), if (blank) "" else ((4 - k) * step).toString())
            // On its side, each Day's two bars as thick as its row allows, up to 10 dp.
            val side = fit.layout == R.layout.widget_column_tall
            val thick = (((fit.chart - TALL_LABELS) / 7 - 5) / 2).coerceIn(3f, 10f)
            // Days closer together in a narrow chart.
            val width = if (fit.layout == R.layout.widget_split) (fit.size.width - 2 * PAD - 12) * 0.47f else fit.size.width - 2 * PAD
            val gap = if (fit.layout == R.layout.widget_column && fit.size.width >= 250f) 8f else if (width < 142f) 2f else 3f
            val pad = List(7 - days.size) { null } + days
            for ((i, day) in pad.withIndex()) {
                val today = i == 6
                val alpha = if (today) 1f else 0.8f
                v.setProgressBar(id(ctx, "earned$i"), 4 * step, day?.earned ?: 0, false)
                v.setProgressBar(id(ctx, "spent$i"), 4 * step, day?.spent ?: 0, false)
                v.setColorStateList(id(ctx, "earned$i"), "setProgressTintList", ColorStateList.valueOf(over(VoucherColors.VOUCHER, alpha, surface)))
                v.setColorStateList(id(ctx, "spent$i"), "setProgressTintList", ColorStateList.valueOf(over(VoucherColors.SPEND, alpha, surface)))
                val letter = id(ctx, "letter$i")
                v.setTextViewText(letter, day?.date?.dayOfWeek?.name?.take(1) ?: "")
                v.setTextColor(letter, if (today && !blank) VoucherColors.INK else VoucherColors.FAINT)
                if (side) {
                    v.setViewLayoutHeight(id(ctx, "earned$i"), thick, TypedValue.COMPLEX_UNIT_DIP)
                    v.setViewLayoutHeight(id(ctx, "spent$i"), thick, TypedValue.COMPLEX_UNIT_DIP)
                } else if (i < 6) {
                    v.setViewLayoutMargin(id(ctx, "day$i"), RemoteViews.MARGIN_END, gap, TypedValue.COMPLEX_UNIT_DIP)
                    v.setViewLayoutMargin(letter, RemoteViews.MARGIN_END, gap, TypedValue.COMPLEX_UNIT_DIP)
                }
            }
            v.setContentDescription(R.id.chart, if (blank) null else "Last 7 days: " + days.joinToString("; ") {
                "${it.date.dayOfWeek.name.lowercase().replaceFirstChar(Char::uppercase)} ${it.earned} earned, ${it.spent} spent"
            })
        }

        private data class Bar(val name: String, val percent: Int, val color: Int, val earned: Int)

        private fun progress(d: Decision): List<Bar> {
            val sources = d.status?.optJSONObject("today")?.optJSONArray("sources") ?: return emptyList()
            return (0 until sources.length()).map { sources.getJSONObject(it) }
                .filter { it.optBoolean("on") }
                .map { s -> Bar(nameOf(s), (100 * s.optInt("progress") / s.optInt("every").coerceAtLeast(1)).coerceIn(0, 100), colorOf(s), s.optInt("earned")) }
                .sortedByDescending { it.percent }
        }

        /** The minute-based source closest to its next Voucher, and the minutes it still needs. */
        private fun closest(d: Decision): Pair<String, Int>? {
            val sources = d.status?.optJSONObject("today")?.optJSONArray("sources") ?: return null
            return (0 until sources.length()).map { sources.getJSONObject(it) }
                .filter { it.optBoolean("on") && it.optString("kind") != "steps" && it.optInt("progress") > 0 }
                .minByOrNull { it.optInt("every") - it.optInt("progress") }
                ?.let { nameOf(it) to it.optInt("every") - it.optInt("progress") }
        }
    }
}

/** The last seven Days from the Ledger, oldest first, fetched at most every 15
 *  minutes; the widget is drawn again when a fetch brings new numbers. */
object Week {
    data class Day(val date: LocalDate, val earned: Int, val spent: Int)

    @Volatile internal var cached: List<Day> = emptyList()
    @Volatile internal var fetchedAt = 0L

    private val fetching = AtomicBoolean(false)

    fun days(ctx: Context): List<Day> {
        val app = ctx.applicationContext
        if (System.currentTimeMillis() - fetchedAt > 15 * 60_000 && fetching.compareAndSet(false, true)) {
            Thread {
                try {
                    // Not connected: look again in a minute.
                    val c = Store.connection(app) ?: run { fetchedAt = System.currentTimeMillis() - 14 * 60_000; return@Thread }
                    runCatching {
                        val conn = java.net.URL("${c.url}/history?days=7").openConnection() as java.net.HttpURLConnection
                        conn.connectTimeout = 5000; conn.readTimeout = 5000
                        c.code?.let { conn.setRequestProperty("Authorization", "Bearer $it") }
                        val json = org.json.JSONArray(conn.inputStream.bufferedReader().readText())
                        (0 until json.length()).map { json.getJSONObject(it) }.map {
                            Day(LocalDate.parse(it.getString("day")), it.optInt("earned"), it.optInt("redeemed"))
                        }
                    }.onSuccess { days ->
                        fetchedAt = System.currentTimeMillis()
                        if (days != cached) {
                            cached = days
                            // Caught: an uncaught error on this thread would take the Enforcer down with it.
                            runCatching { VoucherWidget.updateAll(app, Surfaces.last ?: Enforcer.decide(app, Store.lastStatus(app), Store.connection(app))) }
                        }
                    }.onFailure {
                        // Try again in a minute rather than fifteen.
                        fetchedAt = System.currentTimeMillis() - 14 * 60_000
                    }
                } finally {
                    fetching.set(false)
                }
            }.start()
        }
        return cached
    }
}
