package io.github.comprehensivejason.voucher.wear

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.toArgb
import io.github.comprehensivejason.voucher.VoucherColors
import io.github.comprehensivejason.voucher.watch.Glance
import io.github.comprehensivejason.voucher.watchlink.R
import java.io.ByteArrayOutputStream

/**
 * The Tile's picture: the Bank around the edge (in Curfew only the ring's
 * track: BankTileService lays how much of Curfew has passed over it, since that moves
 * and a picture can't), the Voucher with its stub and
 * what one is worth, and below it a small ring each for the Daily goal and the
 * three sources closest to their next Voucher. A Tile can't cut notches and
 * dashes out of a shape or use the app's fonts, so the Tile is this picture,
 * in the app's own drawing units (Grid). Rules' preview draws the same.
 */
class TileArt(context: Context) {
    private val word: Typeface = context.resources.getFont(R.font.space_grotesk_bold)
    private val number: Typeface = context.resources.getFont(R.font.jetbrains_mono_bold)
    private val small: Typeface = context.resources.getFont(R.font.jetbrains_mono_medium)

    /** The pictures a Tile changes between by the clock: [LATE] is so close to Curfew that a Voucher no longer lasts its full length, and [SICK] a sick Day that has torn its most. */
    enum class Time { DAY, LATE, SICK, NIGHT }

    /** What a Voucher looks like in each state: its colors, and the edge ring's. */
    private class Look(val fill: Int, val ink: Int, val stack: List<Int>, val edge: Int, val track: Int)

    private fun look(g: Glance, time: Time): Look = when {
        g.released -> Look(VoucherColors.RAISED, VoucherColors.MUTED, emptyList(), VoucherColors.LINE_STRONG, VoucherColors.RAISED)
        time == Time.NIGHT -> Look(VoucherColors.NIGHT_VOUCHER, VoucherColors.NIGHT_BRIGHT, Ink.nightStack.map { it.toArgb() }, VoucherColors.NIGHT, VoucherColors.NIGHT_RAISED)
        g.bank == 0 -> Look(VoucherColors.RAISED, VoucherColors.MUTED, emptyList(), VoucherColors.VOUCHER, Ink.voucherLine.toArgb())
        time == Time.SICK -> Look(VoucherColors.RAISED, VoucherColors.SICK, emptyList(), VoucherColors.VOUCHER, Ink.voucherLine.toArgb())
        g.bank >= g.limit -> Look(VoucherColors.GOAL, VoucherColors.VOUCHER_ON, Ink.goalStack.map { it.toArgb() }, VoucherColors.GOAL, Ink.voucherLine.toArgb())
        else -> Look(VoucherColors.VOUCHER, VoucherColors.VOUCHER_ON, Ink.voucherStack.map { it.toArgb() }, VoucherColors.VOUCHER, Ink.voucherLine.toArgb())
    }

    /** The picture as PNG bytes, [px] across. */
    fun png(g: Glance, time: Time, px: Int): ByteArray {
        val night = time == Time.NIGHT
        val bitmap = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888)
        val c = Canvas(bitmap)
        c.drawColor(0xFF000000.toInt())
        c.scale(px / Grid.DRAWN, px / Grid.DRAWN)
        val look = look(g, time)
        val share = if (night && !g.released) 0f else g.bank.toFloat() / g.limit
        ring(c, MIDDLE, MIDDLE, EDGE, EDGE_BAND, look.track, look.edge, share, Paint.Cap.ROUND)
        voucher(c, g, time, look)
        rings(c, g)
        return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it); bitmap.recycle() }.toByteArray()
    }

    private fun voucher(c: Canvas, g: Glance, time: Time, look: Look) {
        c.save()
        c.translate(MIDDLE - Ticket.WIDTH * SCALE / 2, TOP)
        for (k in (g.bank - 1).coerceIn(0, look.stack.size) downTo 1) c.drawPath(Ticket.behind(k, SCALE).asAndroidPath(), fill(look.stack[k - 1]))
        c.drawPath(Ticket.path(Ticket.Part.WHOLE, 0, SCALE).asAndroidPath(), fill(look.fill))

        val stub = Ticket.SEAM * SCALE / 2
        text(c, "${g.bank}", stub, 55f, 56f, 76f, number, look.ink)
        text(c, "/${g.limit}", stub, 98f, 23f, 76f, small, faded(look.ink, 0.75f))

        val left = Ticket.SEAM * SCALE
        val room = (Ticket.WIDTH - Ticket.SEAM) * SCALE
        val middle = left + room / 2
        val high = Ticket.HEIGHT * SCALE / 2
        when {
            g.released -> text(c, "Released", middle, high, 38f, room - 36, word, look.ink)
            time == Time.NIGHT -> text(c, g.curfewEnd, middle, high, 48f, room - 36, number, look.ink)
            g.bank == 0 -> {
                val next = g.rings.firstOrNull()
                if (next == null) text(c, "None yet", middle, high, 38f, room - 36, word, look.ink)
                else {
                    text(c, "Next in", middle, 43f, 24f, room - 36, word, look.ink)
                    text(c, next.left, middle, 83f, 38f, room - 36, number, VoucherColors.INK)
                }
            }
            time == Time.SICK -> text(c, "Sick Day", middle, high, 38f, room - 36, word, look.ink)
            else -> {
                // What tearing one gives, with the widget's play mark after it.
                // Close to Curfew, when it ends: the minutes left would soon be wrong.
                // No mark once the running Unlock already lasts until then: one more adds nothing.
                val play = if (time == Time.LATE && runsToCurfew(g)) 0f else 24f
                val gap = if (play > 0) 8f else 0f
                val label = if (time == Time.LATE) "to ${curfewStart(g)}" else "${g.unlockMinutes} min"
                val size = fit(label, 42f, room - 36 - play - gap, number)
                val long = paint(number, size, look.ink).measureText(label)
                val from = middle - (long + gap + play) / 2
                text(c, label, from + long / 2, high, size, long + 1, number, look.ink)
                if (play > 0) c.drawPath(Path().apply {
                    val u = play / 12
                    val x = from + long + gap
                    val y = high - play / 2
                    moveTo(x + 2.2f * u, y + 1.2f * u); lineTo(x + 10.8f * u, y + 6f * u); lineTo(x + 2.2f * u, y + 10.8f * u); close()
                }, fill(look.ink))
            }
        }
        c.restore()
    }

    /** The Daily goal in gold, then the sources in their own colors, centered as a row. */
    private fun rings(c: Canvas, g: Glance) {
        val goal = g.goalTarget > 0
        val sources = g.rings
        var x = MIDDLE - (sources.size * SOURCE + (if (goal) GOAL else 0f) + GAP * (sources.size - if (goal) 0 else 1)) / 2
        if (goal) {
            small(c, x + GOAL / 2, GOAL, VoucherColors.GOAL_TRACK, VoucherColors.GOAL, g.goalDone.toFloat() / g.goalTarget, g.goalDone, VoucherColors.GOAL)
            x += GOAL + GAP
        }
        for (s in sources) {
            small(c, x + SOURCE / 2, SOURCE, VoucherColors.over(s.color, 0.25f, VoucherColors.SURFACE), s.color, s.share.toFloat(), s.earned, VoucherColors.INK)
            x += SOURCE + GAP
        }
    }

    /** The widget's progress circle, [size] across, with a count inside. */
    private fun small(c: Canvas, x: Float, size: Float, track: Int, color: Int, share: Float, count: Int, ink: Int) {
        val band = size / 7.5f
        ring(c, x, ROW, size / 2.8f + band / 2, band, track, color, share, Paint.Cap.BUTT)
        text(c, "$count", x, ROW, size * 0.38f, size * 0.62f, number, ink)
    }

    private fun ring(c: Canvas, x: Float, y: Float, r: Float, width: Float, track: Int, color: Int, share: Float, cap: Paint.Cap) {
        val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = width }
        c.drawCircle(x, y, r, p.apply { this.color = track })
        // Nothing drawn for none: a round cap on an empty arc is a dot.
        if (share > 0) c.drawArc(RectF(x - r, y - r, x + r, y + r), -90f, 360 * share.coerceAtMost(1f), false, p.apply { this.color = color; strokeCap = cap })
    }

    /** [words] centered on ([x], [y]) by the height of a digit, made smaller to stay within [room]. */
    private fun text(c: Canvas, words: String, x: Float, y: Float, size: Float, room: Float, face: Typeface, color: Int) {
        val p = paint(face, fit(words, size, room, face), color).apply { textAlign = Paint.Align.CENTER }
        val digit = android.graphics.Rect().also { p.getTextBounds("0", 0, 1, it) }
        c.drawText(words, x, y - digit.exactCenterY(), p)
    }

    private fun fit(words: String, size: Float, room: Float, face: Typeface): Float =
        size * (room / paint(face, size, 0).measureText(words)).coerceAtMost(1f)

    private fun paint(face: Typeface, size: Float, color: Int) =
        Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
            typeface = face; textSize = size; this.color = color
            // As tight as the app's slip sets its big number.
            if (face === number) letterSpacing = -0.03f
        }

    private fun fill(color: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color }

    companion object {
        private const val MIDDLE = Grid.DRAWN / 2
        /** The ring around the edge: how far out its middle is, and how wide it is. */
        const val EDGE = 219f
        const val EDGE_BAND = 8f
        /** The Voucher, 330 across so the row below clears the screen's edge. */
        private const val SCALE = 330f / Ticket.WIDTH
        private const val TOP = 126f
        /** The row of rings: how far down, how big each is, and the space between them. */
        private const val ROW = 334f
        private const val GOAL = 72f
        private const val SOURCE = 64f
        private const val GAP = 8f

        /** The picture in words, for a screen reader. */
        fun says(g: Glance, time: Time): String = listOfNotNull(
            "${g.bank} of ${g.limit} Vouchers in the Bank",
            when {
                g.released -> "Released"
                time == Time.NIGHT -> "Curfew until ${g.curfewEnd}"
                g.bank == 0 -> g.rings.firstOrNull()?.let { "Next in ${it.left}" }
                time == Time.SICK -> "Sick Day. None left to tear"
                time == Time.LATE && runsToCurfew(g) -> "Unlocked until Curfew at ${curfewStart(g)}"
                time == Time.LATE -> "One unlocks until Curfew at ${curfewStart(g)}"
                else -> "One unlocks ${g.unlockMinutes} minutes"
            },
            if (g.goalTarget > 0) "Today ${g.goalDone} of ${g.goalTarget}" else null,
        ).joinToString(". ")

        /** Whether the running Unlock leaves no whole minute before Curfew for another Voucher. */
        private fun runsToCurfew(g: Glance) = (g.unlockEndsAt ?: 0) > (g.curfewStartsAt ?: Long.MAX_VALUE) - 60

        private fun curfewStart(g: Glance) = clock((g.curfewStartsAt ?: 0) * 1000)

        private fun faded(color: Int, alpha: Float) = (Math.round(alpha * 255) shl 24) or (color and 0xFFFFFF)
    }
}
