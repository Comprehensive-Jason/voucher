package io.github.comprehensivejason.voucher.wear

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.wear.compose.foundation.lazy.ScalingLazyColumn
import androidx.wear.compose.foundation.lazy.items
import androidx.wear.compose.foundation.lazy.rememberScalingLazyListState
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.material3.Text
import io.github.comprehensivejason.voucher.watch.Glance

/** Just torn, for `minutes`: "Why now?", with every answer; the bezel scrolls
 *  to the last ones. Swipe it away to skip. A tear that carries on an Unlock
 *  [keeps] the last reason by itself, so it asks "Still bored?" with that
 *  answer outlined. */
@Composable
fun Torn(minutes: Int, keeps: String?, onAnswer: (String) -> Unit) {
    val list = rememberScalingLazyListState(initialCenterItemIndex = 0)
    // Set once: a kept reason that arrives late is outlined where it is, so no answer moves under a finger.
    val rows = remember { Glance.reasonRows(keeps) }
    BoxWithConstraints(Modifier.fillMaxSize().background(Ink.black)) {
        val grid = Grid(maxWidth.value)
        ScreenScaffold(scrollState = list, timeText = {}) {
            ScalingLazyColumn(
                state = list,
                contentPadding = PaddingValues(start = grid.d(82), end = grid.d(82), top = grid.d(42), bottom = grid.d(96)),
                autoCentering = null,
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(grid.d(8)),
            ) {
                item {
                    Row(horizontalArrangement = Arrangement.spacedBy(grid.d(10)), verticalAlignment = Alignment.CenterVertically) {
                        Text("Unlocked", color = Ink.spend, fontSize = grid.t(28), fontWeight = FontWeight.Bold)
                        Text("$minutes min", color = Ink.spend, fontSize = grid.t(28), fontWeight = FontWeight.Bold, fontFamily = Face.mono)
                    }
                }
                item { Text(Glance.question(keeps), color = Ink.ink, fontSize = grid.t(26), fontWeight = FontWeight.Bold, maxLines = 1) }
                items(rows) { row -> Answers(grid, row, keeps, onAnswer) }
            }
            // Over the answers, and under the scroll bar.
            EdgeRing(Ink.spend, Ink.spend, 1f)
        }
    }
}

@Composable
private fun Answers(grid: Grid, row: List<String>, keeps: String?, onAnswer: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(grid.d(8))) {
        row.forEach { reason ->
            Box(
                Modifier.weight(1f).height(grid.d(80)).clip(CircleShape).background(Ink.raised)
                    .then(if (reason.lowercase() == keeps) Modifier.border(grid.d(3), Ink.ink, CircleShape) else Modifier)
                    .clickable(role = Role.Button) { onAnswer(reason) },
                contentAlignment = Alignment.Center,
            ) {
                Text(reason, color = Ink.ink, fontSize = grid.t(26), fontWeight = FontWeight.Medium)
            }
        }
    }
}

/** The tear didn't go through, or the phone didn't answer (`answered` false):
 *  then it may have gone through after all, so the Bank isn't drawn or
 *  promised. Trying again asks about that tear (WatchApp), so it can't
 *  tear a second one. */
@Composable
fun Failed(g: Glance?, answered: Boolean, onRetry: () -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize().background(Ink.black)) {
        val grid = Grid(maxWidth.value)
        if (g != null && answered) EdgeRing(Ink.voucherLine, Ink.voucher, g.bank.toFloat() / g.limit)
        Column(
            Modifier.offset(grid.d(77), grid.d(96)).width(grid.d(300)),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(grid.d(12)),
        ) {
            Canvas(Modifier.size(grid.d(44))) {
                val s = size.width / 24f
                drawCircle(Ink.worse, 9 * s, center, style = Stroke(2.2f * s))
                drawLine(Ink.worse, Offset(12 * s, 7 * s), Offset(12 * s, 13 * s), 2.2f * s, StrokeCap.Round)
                drawLine(Ink.worse, Offset(12 * s, 16.5f * s), Offset(12 * s, 17f * s), 2.2f * s, StrokeCap.Round)
            }
            Text(if (answered) "Didn't tear" else "No answer", color = Ink.ink, fontSize = grid.t(32), fontWeight = FontWeight.Bold)
            Text(if (answered) "It didn't go through. The Voucher is still in the Bank." else "The phone didn't answer. Trying again won't tear a second one.",
                color = Ink.muted, fontSize = grid.t(24),
                fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
        }
        Box(
            Modifier.offset(grid.d(107), grid.d(300)).size(grid.d(240), grid.d(92)).clip(CircleShape).background(Ink.voucher)
                .clickable(role = Role.Button) { onRetry() },
            contentAlignment = Alignment.Center,
        ) {
            Text("Try again", color = Ink.voucherOn, fontSize = grid.t(26), fontWeight = FontWeight.Bold)
        }
    }
}
