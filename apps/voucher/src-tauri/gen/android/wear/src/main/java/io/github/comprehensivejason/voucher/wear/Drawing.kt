package io.github.comprehensivejason.voucher.wear

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.comprehensivejason.voucher.VoucherColors
import io.github.comprehensivejason.voucher.watchlink.R

/**
 * The screens are drawn on the design canvas at 454 across (the emulator's
 * screen, 2 px per dp). This turns those numbers into this watch's size, so a
 * smaller screen gets the same drawing a little tighter.
 */
class Grid(screenDp: Float) {
    private val s = screenDp / DRAWN
    fun d(px: Number): Dp = (px.toFloat() * s).dp
    fun t(px: Number): TextUnit = (px.toFloat() * s).sp

    companion object { const val DRAWN = 454f }
}

/** Voucher's tokens (VoucherColors, shared with the phone), as Compose colors. */
object Ink {
    val black = Color.Black
    val ink = Color(VoucherColors.INK)
    val muted = Color(VoucherColors.MUTED)
    val faint = Color(VoucherColors.FAINT)
    val line = Color(VoucherColors.LINE)
    val lineStrong = Color(VoucherColors.LINE_STRONG)
    val raised = Color(VoucherColors.RAISED)
    val voucher = Color(VoucherColors.VOUCHER)
    val voucherOn = Color(VoucherColors.VOUCHER_ON)
    val voucherStack = listOf(Color(VoucherColors.VOUCHER_DEEP), Color(VoucherColors.VOUCHER_DEEPER))
    val voucherLine = mix(voucher, 0.42f)
    val goal = Color(VoucherColors.GOAL)
    val goalStack = listOf(Color(VoucherColors.GOAL_DEEP), Color(VoucherColors.GOAL_DEEPER))
    val goalTrack = Color(VoucherColors.GOAL_TRACK)
    val spend = Color(VoucherColors.SPEND)
    val spendLine = mix(spend, 0.35f)
    val worse = Color(VoucherColors.WORSE_TEXT)
    val night = Color(VoucherColors.NIGHT)
    val nightRaised = Color(VoucherColors.NIGHT_RAISED)
    val nightVoucher = Color(VoucherColors.NIGHT_VOUCHER)
    val nightStack = listOf(Color(VoucherColors.NIGHT_STACK_1), Color(VoucherColors.NIGHT_STACK_2))
    val nightMuted = Color(VoucherColors.NIGHT_MUTED)
    val nightBright = Color(VoucherColors.NIGHT_BRIGHT)

    /** A share of a color over the ground, as theme.css's color-mix lines (in sRGB, close enough here). */
    private fun mix(c: Color, share: Float): Color {
        val g = Color(VoucherColors.GROUND)
        return Color(
            g.red + (c.red - g.red) * share,
            g.green + (c.green - g.green) * share,
            g.blue + (c.blue - g.blue) * share,
        )
    }
}

/** The app's own faces, as the widget uses them: Space Grotesk for words, JetBrains Mono for numbers. */
object Face {
    val text = FontFamily(
        Font(R.font.space_grotesk_regular, FontWeight.Normal),
        Font(R.font.space_grotesk_medium, FontWeight.Medium),
        Font(R.font.space_grotesk_bold, FontWeight.Bold),
    )
    val mono = FontFamily(
        Font(R.font.jetbrains_mono_medium, FontWeight.Medium),
        Font(R.font.jetbrains_mono_bold, FontWeight.Bold),
    )
}

/** A ring around the screen's edge: [track] all the way round, [fill] for [share] of it, from the top. */
@Composable
fun EdgeRing(track: Color, fill: Color, share: Float, radius: Float = 219f, stroke: Float = 8f) {
    Canvas(Modifier.fillMaxSize()) {
        val s = size.width / Grid.DRAWN
        val r = radius * s
        val topLeft = Offset(size.width / 2 - r, size.height / 2 - r)
        val box = Size(2 * r, 2 * r)
        drawArc(track, 0f, 360f, false, topLeft, box, style = Stroke(stroke * s))
        if (share > 0f) {
            drawArc(fill, -90f, 360f * share.coerceAtMost(1f), false, topLeft, box,
                style = Stroke(stroke * s, cap = StrokeCap.Round))
        }
    }
}
