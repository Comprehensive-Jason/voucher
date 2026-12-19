package io.github.comprehensivejason.voucher.wear

import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathOperation

/**
 * A Voucher's shape, as Today and the widget draw it: notches above and below
 * the tear line, and the tear line a row of dashes. Both are cut out rather
 * than painted, so whatever is behind shows through. In the design canvas's
 * units (Grid), with Today's 116 px tall Voucher scaled to 140.
 */
object Ticket {
    const val WIDTH = 350f
    const val HEIGHT = 140f
    /** Where the stub meets the body, from the left: 30% across, as on Today. */
    const val SEAM = 105f
    /** How much higher, and narrower on each side, each Voucher behind is. */
    const val LIFT = 14f
    const val INSET = 18f
    private const val CORNER = 20f
    private const val NOTCH = 13f

    // Today's eight 2.5 x 7.25 dashes, 4 apart from each other and from the notches.
    private const val TODAY = HEIGHT / 116f
    private const val DASHES = 8
    private const val DASH_WIDTH = 2.5f * TODAY
    private const val DASH = 7.25f * TODAY
    private const val DASH_TOP = 15f * TODAY
    private const val DASH_STEP = 11.25f * TODAY

    enum class Part { WHOLE, STUB, BODY }

    /**
     * [part] of the Voucher [level] places back (0 is the front one) at
     * [scale] pixels a unit, from the front one's top left corner. Every
     * level's seam is at the same place across, so notches and dashes line up.
     */
    fun path(part: Part, level: Int, scale: Float): Path {
        val top = -LIFT * level
        val left = if (part == Part.BODY) SEAM else INSET * level
        val right = if (part == Part.STUB) SEAM else WIDTH - INSET * level
        val round = CornerRadius(CORNER * scale)
        val card = Path().apply {
            addRoundRect(RoundRect(
                Rect(left * scale, top * scale, right * scale, (top + HEIGHT) * scale),
                topLeft = if (part == Part.BODY) CornerRadius.Zero else round,
                bottomLeft = if (part == Part.BODY) CornerRadius.Zero else round,
                topRight = if (part == Part.STUB) CornerRadius.Zero else round,
                bottomRight = if (part == Part.STUB) CornerRadius.Zero else round,
            ))
        }
        val cuts = dashes(level, scale).apply {
            addOval(Rect(Offset(SEAM * scale, top * scale), NOTCH * scale))
            addOval(Rect(Offset(SEAM * scale, (top + HEIGHT) * scale), NOTCH * scale))
        }
        return Path.combine(PathOperation.Difference, card, cuts)
    }

    /** The whole Voucher [level] places back with the front one's dashes cut
     *  through it too, so at rest the tear line is clear all the way down. */
    fun behind(level: Int, scale: Float): Path =
        Path.combine(PathOperation.Difference, path(Part.WHOLE, level, scale), dashes(0, scale))

    private fun dashes(level: Int, scale: Float) = Path().apply {
        for (n in 0 until DASHES) {
            val y = DASH_TOP + n * DASH_STEP - LIFT * level
            addRoundRect(RoundRect(
                Rect((SEAM - DASH_WIDTH / 2) * scale, y * scale, (SEAM + DASH_WIDTH / 2) * scale, (y + DASH) * scale),
                CornerRadius(DASH_WIDTH / 2 * scale),
            ))
        }
    }
}
