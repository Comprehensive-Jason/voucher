package io.github.comprehensivejason.voucher.wear

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.wear.compose.foundation.lazy.ScalingLazyColumn
import androidx.wear.compose.foundation.lazy.items
import androidx.wear.compose.foundation.lazy.ScalingLazyListState
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.material3.Text
import io.github.comprehensivejason.voucher.watch.Glance

/**
 * Today: every switched-on source, closest to its next Voucher first, with
 * what's left to it and how many it has earned today. The bezel scrolls it.
 * [state] comes from [Pages], which needs to know when the list is at its top.
 * The design canvas's row 3, A.
 */
@Composable
fun Today(g: Glance, state: ScalingLazyListState) {
    BoxWithConstraints(Modifier.fillMaxSize().background(Ink.black)) {
        val grid = Grid(maxWidth.value)
        ScreenScaffold(scrollState = state) { padding ->
            ScalingLazyColumn(
                state = state,
                contentPadding = padding,
                autoCentering = null,
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(grid.d(18)),
            ) {
                item {
                    Row(horizontalArrangement = Arrangement.spacedBy(grid.d(14)), verticalAlignment = Alignment.Bottom) {
                        Text("Today", color = Ink.ink, fontSize = grid.t(32), fontWeight = FontWeight.Bold)
                        if (g.goalTarget > 0) {
                            Text("${g.goalDone} of ${g.goalTarget}", color = Ink.goal, fontSize = grid.t(26), fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
                        }
                    }
                }
                items(g.sources) { s -> SourceRow(grid, s) }
                if (g.sources.isEmpty()) {
                    item { Text("No sources are on", color = Ink.muted, fontSize = grid.t(24)) }
                }
                if (g.streak > 0) {
                    item {
                        Text("Streak: ${g.streak} ${if (g.streak == 1) "Day" else "Days"}", color = Ink.muted, fontSize = grid.t(24),
                            fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
                    }
                }
            }
        }
    }
}

@Composable
private fun SourceRow(grid: Grid, s: Glance.Source) {
    val color = Color(s.color)
    Column(Modifier.fillMaxWidth().padding(horizontal = grid.d(16)), verticalArrangement = Arrangement.spacedBy(grid.d(8))) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(grid.d(12))) {
            androidx.compose.foundation.layout.Box(Modifier.size(grid.d(14)).background(color, CircleShape))
            Text(s.name, color = Ink.ink, fontSize = grid.t(26), fontWeight = FontWeight.Medium, maxLines = 1, modifier = Modifier.weight(1f))
            Text(s.left, color = Ink.muted, fontSize = grid.t(24), fontFamily = FontFamily.Monospace, maxLines = 1)
            Text("+${s.earned}", color = Ink.voucher, fontSize = grid.t(24), fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace,
                textAlign = TextAlign.End, modifier = Modifier.width(grid.d(44)))
        }
        Bar(grid, s.share.toFloat(), color)
    }
}
