package io.github.comprehensivejason.voucher.wear

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.wear.compose.material3.Text
import io.github.comprehensivejason.voucher.watch.Glance
import io.github.comprehensivejason.voucher.watchlink.R

/** Today's goal as the strip widget draws it: how far along as a gold ring,
 *  today's count inside, and the Streak beside it under its flame. */
@Composable
fun Goal(grid: Grid, g: Glance, ring: Int, streak: Boolean = true) {
    val days = g.streak.takeIf { streak && it > 0 }
    Row(
        Modifier.clearAndSetSemantics {
            contentDescription = "Today ${g.goalDone} of ${g.goalTarget}" + (days?.let { ". $it day streak" } ?: "")
        },
        horizontalArrangement = Arrangement.spacedBy(grid.d(8)), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(grid.d(ring)), contentAlignment = Alignment.Center) {
            Canvas(Modifier.fillMaxSize()) {
                // widget_strip_ring's proportions: a band 1/7.5 of it across, its hole 1/2.8 in radius.
                val band = size.width / 7.5f
                val inset = size.width / 2 - size.width / 2.8f - band / 2
                val box = Size(size.width - 2 * inset, size.height - 2 * inset)
                drawArc(Ink.goalTrack, 0f, 360f, false, Offset(inset, inset), box, style = Stroke(band))
                if (g.goalTarget > 0) {
                    drawArc(Ink.goal, -90f, 360f * (g.goalDone.toFloat() / g.goalTarget).coerceIn(0f, 1f), false,
                        Offset(inset, inset), box, style = Stroke(band, cap = StrokeCap.Butt))
                }
            }
            val count = "${g.goalDone}"
            Text(count, color = Ink.goal, fontSize = grid.t(minOf(ring * 0.38f, ring * 0.62f / (0.6f * count.length))),
                fontWeight = FontWeight.Bold, fontFamily = Face.mono, maxLines = 1)
        }
        if (days != null) Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Image(painterResource(R.drawable.widget_flame), null, Modifier.size(grid.d(ring * 0.36f)))
            Text("$days", color = Ink.goal, fontSize = grid.t(ring * 0.34f), lineHeight = grid.t(ring * 0.4f), fontWeight = FontWeight.Bold, maxLines = 1)
        }
    }
}
