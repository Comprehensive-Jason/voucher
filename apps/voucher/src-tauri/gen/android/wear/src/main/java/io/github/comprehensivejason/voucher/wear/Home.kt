package io.github.comprehensivejason.voucher.wear

import android.view.HapticFeedbackConstants
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.wear.compose.material3.Text
import io.github.comprehensivejason.voucher.watch.Glance
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.ceil

/** How far right the body has to go, as a share of its width, before letting go tears it. */
private const val TEAR_AT = 0.6f

/**
 * What the app opens to: the slip (drawn as on the phone), in whichever state
 * the Bank is in. Drag the body right to tear a Voucher. Today is the next
 * screen down (a swipe up or the bezel); [onToday] goes there. Drawn from the
 * design canvas's row 2.
 */
@Composable
fun Home(
    g: Glance,
    now: Long,
    inReach: Boolean,
    lastSeen: Long,
    tearing: Boolean,
    onTear: () -> Unit,
    onToday: () -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize().background(Ink.black)) {
        val grid = Grid(maxWidth.value)
        val curfew = g.curfewAt(now)
        val running = !curfew && (g.unlockEndsAt ?: 0) > now
        when {
            !inReach -> Away(grid, g, lastSeen)
            g.released -> Released(grid, g, onToday)
            curfew -> Curfew(grid, g)
            running -> Running(grid, g, g.unlockEndsAt!! - now, tearing, onTear)
            g.bank == 0 -> Empty(grid, g)
            else -> Ready(grid, g, tearing, onTear, onToday)
        }
    }
}

@Composable
private fun Ready(grid: Grid, g: Glance, tearing: Boolean, onTear: () -> Unit, onToday: () -> Unit) {
    EdgeRing(Ink.voucherLine, Ink.voucher, g.bank.toFloat() / g.limit)
    Slip(grid, top = 148, bank = g.bank, cap = "ALL DISTRACTIONS", big = "${g.unlockMinutes} min",
        fill = Ink.voucher, ink = Ink.voucherOn, tearable = true, tearing = tearing, onTear = onTear)
    Line(grid, 318) {
        Text(if (tearing) "Tearing…" else "Drag right to tear", color = Ink.muted, fontSize = grid.t(26), fontWeight = FontWeight.Medium)
        if (!tearing) Chevrons(grid, Ink.muted)
    }
    TodayCue(grid, g, onToday)
}

@Composable
private fun Running(grid: Grid, g: Glance, left: Long, tearing: Boolean, onTear: () -> Unit) {
    val length = g.unlockMinutes * 60L
    EdgeRing(Ink.spendLine, Ink.spend, left.toFloat() / maxOf(length, left))
    Line(grid, 76) {
        // "12 h 45 min left" is wider than the screen is here at 40.
        Text(timeLeft(left), color = Ink.spend, fontSize = grid.t(if (left > 59 * 60) 30 else 40), fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
    }
    if (g.bank > 0) {
        Slip(grid, top = 152, bank = g.bank, cap = "EXTEND", big = "+${g.unlockMinutes} min",
            fill = Ink.voucher, ink = Ink.voucherOn, tearable = true, tearing = tearing, onTear = onTear)
        Line(grid, 320) { Text(if (tearing) "Tearing…" else "Drag right to tear another", color = Ink.muted, fontSize = grid.t(24), fontWeight = FontWeight.Medium) }
    } else {
        Dashed(grid, 152, "No Vouchers to add", null)
    }
    Line(grid, 362) { Text("Locks again at ${clock(g.unlockEndsAt!! * 1000)}", color = Ink.faint, fontSize = grid.t(24), fontWeight = FontWeight.Medium) }
}

@Composable
private fun Curfew(grid: Grid, g: Glance) {
    EdgeRing(Ink.nightRaised, Ink.night, g.bank.toFloat() / g.limit)
    Slip(grid, top = 148, bank = null, cap = "OPENS AT", big = g.curfewEnd,
        fill = Ink.nightVoucher, ink = Ink.nightBright, tearable = false, tearing = false, onTear = {})
    Line(grid, 318) { Text("Nothing unlocks tonight", color = Ink.nightMuted, fontSize = grid.t(26), fontWeight = FontWeight.Medium) }
    Line(grid, 362) { Text("${g.bank} of ${g.limit} in the Bank", color = Ink.nightMuted, fontSize = grid.t(24), fontWeight = FontWeight.Medium) }
}

/** The phone released in Rules: nothing is blocked there, so there's nothing to tear. */
@Composable
private fun Released(grid: Grid, g: Glance, onToday: () -> Unit) {
    EdgeRing(Ink.raised, Ink.lineStrong, g.bank.toFloat() / g.limit)
    Dashed(grid, 148, "Released", "Nothing is blocked on your phone")
    Line(grid, 318) { Text("Released in Rules", color = Ink.muted, fontSize = grid.t(24), fontWeight = FontWeight.Medium) }
    TodayCue(grid, g, onToday)
}

@Composable
private fun Empty(grid: Grid, g: Glance) {
    EdgeRing(Ink.voucherLine, Ink.voucher, 0f)
    val next = g.rings.firstOrNull()
    Dashed(grid, 148, "No Vouchers yet", next?.let { "The next is ${it.left} away" })
    if (next != null) {
        Box(Modifier.offset(grid.d(107), grid.d(314)).width(grid.d(240))) {
            Column(verticalArrangement = Arrangement.spacedBy(grid.d(8))) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(next.name, color = Color(next.color), fontSize = grid.t(24), fontWeight = FontWeight.Medium)
                    Text("${next.progress.toInt()}/${next.every}", color = Ink.muted, fontSize = grid.t(24), fontFamily = FontFamily.Monospace)
                }
                Bar(grid, next.share.toFloat(), Color(next.color))
            }
        }
    }
    Line(grid, 376) { Text(todayWords(g), color = Ink.goal, fontSize = grid.t(24), fontWeight = FontWeight.Bold) }
}

@Composable
private fun Away(grid: Grid, g: Glance, lastSeen: Long) {
    EdgeRing(Ink.raised, Ink.lineStrong, g.bank.toFloat() / g.limit)
    Line(grid, 86) { Text("Can't reach your phone", color = Ink.ink, fontSize = grid.t(26), fontWeight = FontWeight.Bold) }
    Slip(grid, top = 148, bank = g.bank, cap = "ALL DISTRACTIONS", big = "${g.unlockMinutes} min",
        fill = Ink.raised, ink = Ink.muted, tearable = false, tearing = false, onTear = {})
    Line(grid, 318) { Text("Tearing needs your phone", color = Ink.muted, fontSize = grid.t(24), fontWeight = FontWeight.Medium) }
    if (lastSeen > 0) Line(grid, 360) { Text("As of ${asOf(lastSeen)}", color = Ink.faint, fontSize = grid.t(24), fontFamily = FontFamily.Monospace) }
}

/** "Today 5 of 16", and a chevron below it with room between. A tap goes down to Today. */
@Composable
private fun TodayCue(grid: Grid, g: Glance, onToday: () -> Unit) {
    Box(Modifier.fillMaxWidth().offset(y = grid.d(358)), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier.clip(RoundedCornerShape(grid.d(12))).clickable(role = Role.Button, onClickLabel = "Open Today") { onToday() }.padding(horizontal = grid.d(12)),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(grid.d(14)),
        ) {
            Text(todayWords(g), color = Ink.goal, fontSize = grid.t(24), fontWeight = FontWeight.Bold)
            Canvas(Modifier.size(grid.d(22), grid.d(12))) {
                val s = size.width / 22f
                val w = 2.6f * s
                drawLine(Ink.goal, Offset(3 * s, 3 * s), Offset(11 * s, 9 * s), w, StrokeCap.Round)
                drawLine(Ink.goal, Offset(11 * s, 9 * s), Offset(19 * s, 3 * s), w, StrokeCap.Round)
            }
        }
    }
}

private fun todayWords(g: Glance) = if (g.goalTarget > 0) "Today ${g.goalDone} of ${g.goalTarget}" else "Today"

/**
 * The tear-off slip: a stub that stays and a body that tears off to the right.
 * [bank] shows on the stub; null draws Curfew's moon there instead.
 */
@Composable
private fun Slip(
    grid: Grid,
    top: Int,
    bank: Int?,
    cap: String,
    big: String,
    fill: Color,
    ink: Color,
    tearable: Boolean,
    tearing: Boolean,
    onTear: () -> Unit,
) {
    val dx = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    LaunchedEffect(tearing) { if (!tearing) dx.snapTo(0f) }
    Box(Modifier.offset(grid.d(52), grid.d(top)).size(grid.d(350), grid.d(140))) {
        Row {
            Stub(grid, bank, fill, ink)
            Column(
                Modifier
                    .width(grid.d(245)).fillMaxHeight()
                    // Drag handling before the transform, so it measures the finger, not the moving body.
                    .then(if (!tearable) Modifier else Modifier
                        // Keeps Wear's swipe-right-to-go-back off the body, so a drag here tears.
                        .systemGestureExclusion()
                        .semantics {
                            contentDescription = "Drag right to tear one Voucher"
                            customActions = listOf(CustomAccessibilityAction("Tear one Voucher") { onTear(); true })
                        }
                        .pointerInput(Unit) {
                            val width = size.width.toFloat()
                            detectHorizontalDragGestures(
                                onDragEnd = {
                                    scope.launch {
                                        if (dx.value > width * TEAR_AT) {
                                            view.performHapticFeedback(HapticFeedbackConstants.CONFIRM)
                                            onTear()
                                            dx.animateTo(width * 1.8f, tween(220))
                                        } else {
                                            dx.animateTo(0f, spring())
                                        }
                                    }
                                },
                                onDragCancel = { scope.launch { dx.animateTo(0f, spring()) } },
                            ) { change, by ->
                                change.consume()
                                scope.launch { dx.snapTo((dx.value + by).coerceAtLeast(0f)) }
                            }
                        })
                    .graphicsLayer {
                        val unit = size.width / 245f
                        translationX = dx.value
                        translationY = -dx.value / 13.2f
                        rotationZ = (dx.value / unit / 9.9f).coerceAtMost(30f)
                        transformOrigin = TransformOrigin(0f, 1f)
                    }
                    .clip(RoundedCornerShape(topEnd = grid.d(20), bottomEnd = grid.d(20)))
                    .background(fill)
                    .perforated(grid)
                    .padding(start = grid.d(24)),
                verticalArrangement = Arrangement.Center,
            ) {
                Text(cap, color = ink, fontSize = grid.t(22), fontWeight = FontWeight.Bold, letterSpacing = grid.t(0.9f))
                Text(big, color = ink, fontSize = grid.t(48), fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
            }
        }
        // The notches where the stub meets the body.
        Box(Modifier.offset(grid.d(93), grid.d(-12)).size(grid.d(24)).background(Ink.black, CircleShape))
        Box(Modifier.offset(grid.d(93), grid.d(128)).size(grid.d(24)).background(Ink.black, CircleShape))
    }
}

@Composable
private fun Stub(grid: Grid, bank: Int?, fill: Color, ink: Color) {
    Column(
        Modifier.width(grid.d(105)).fillMaxHeight()
            .background(fill, RoundedCornerShape(topStart = grid.d(20), bottomStart = grid.d(20))),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        if (bank != null) {
            Text("$bank", color = ink, fontSize = grid.t(52), fontWeight = FontWeight.Bold, fontFamily = FontFamily.Monospace)
            Text("BANK", color = ink, fontSize = grid.t(22), fontWeight = FontWeight.Bold, letterSpacing = grid.t(0.9f))
        } else {
            Canvas(Modifier.size(grid.d(36))) {
                val r = size.width * 0.42f
                drawCircle(ink, r, center)
                drawCircle(fill, r, Offset(center.x + r * 0.55f, center.y - r * 0.35f))
            }
            Text("CURFEW", color = ink, fontSize = grid.t(22), fontWeight = FontWeight.Bold, letterSpacing = grid.t(0.9f))
        }
    }
}

/** The dotted seam down the body's left edge. */
private fun Modifier.perforated(grid: Grid) = drawWithContent {
    drawContent()
    val dot = size.width / 245f * 2f
    var y = dot * 2
    while (y < size.height) {
        drawCircle(Color.Black, dot, Offset(dot, y))
        y += dot * 4
    }
}

/** Where the slip would be, with nothing to tear: a dashed outline, as on the phone. */
@Composable
private fun Dashed(grid: Grid, top: Int, title: String, sub: String?) {
    Box(
        Modifier.offset(grid.d(52), grid.d(top)).size(grid.d(350), grid.d(140))
            .drawWithContent {
                drawContent()
                val s = size.width / 350f
                drawRoundRect(
                    Ink.lineStrong,
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(20 * s),
                    style = androidx.compose.ui.graphics.drawscope.Stroke(3 * s, pathEffect = PathEffect.dashPathEffect(floatArrayOf(9 * s, 7 * s))),
                )
            },
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(grid.d(6))) {
            Text(title, color = Ink.ink, fontSize = grid.t(32), fontWeight = FontWeight.Bold)
            if (sub != null) Text(sub, color = Ink.muted, fontSize = grid.t(24), fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
        }
    }
}

/** One centered line of the drawing, its top [top] down. */
@Composable
fun Line(grid: Grid, top: Int, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxWidth().offset(y = grid.d(top)), contentAlignment = Alignment.TopCenter) {
        Row(horizontalArrangement = Arrangement.spacedBy(grid.d(10)), verticalAlignment = Alignment.CenterVertically) { content() }
    }
}

/** The three chevrons after "Drag right to tear", faint to strong. */
@Composable
private fun Chevrons(grid: Grid, color: Color) {
    Canvas(Modifier.size(grid.d(36), grid.d(16))) {
        val s = size.width / 36f
        listOf(3f to 0.3f, 15f to 0.6f, 27f to 1f).forEach { (x, a) ->
            val c = color.copy(alpha = a)
            drawLine(c, Offset(x * s, 2 * s), Offset((x + 6) * s, 8 * s), 2.6f * s, StrokeCap.Round)
            drawLine(c, Offset((x + 6) * s, 8 * s), Offset(x * s, 14 * s), 2.6f * s, StrokeCap.Round)
        }
    }
}

/** How far along a source is to its next Voucher. */
@Composable
fun Bar(grid: Grid, share: Float, color: Color) {
    Box(Modifier.fillMaxWidth().height(grid.d(8)).background(Ink.line, CircleShape)) {
        if (share > 0f) Box(Modifier.fillMaxWidth(share.coerceAtMost(1f)).height(grid.d(8)).background(color, CircleShape))
    }
}

/** What's left of an Unlock: "14 min left", or "2 h 5 min left" from an hour. */
fun timeLeft(seconds: Long): String {
    val m = ceil(seconds / 60.0).toInt()
    return if (m < 60) "$m min left" else "${m / 60} h ${m % 60} min left"
}

/** A time of day, "14:05". */
fun clock(millis: Long): String =
    DateTimeFormatter.ofPattern("HH:mm").format(Instant.ofEpochMilli(millis).atZone(ZoneId.systemDefault()))

/** When the phone was last in reach: "14:05" today, "Thu 14:05" this past week, "Nov 28 14:05" before that. */
fun asOf(millis: Long, now: Long = System.currentTimeMillis(), zone: ZoneId = ZoneId.systemDefault()): String {
    val at = Instant.ofEpochMilli(millis).atZone(zone)
    val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
    val pattern = when {
        at.toLocalDate() == today -> "HH:mm"
        at.toLocalDate() > today.minusDays(7) -> "EEE HH:mm"
        else -> "MMM d HH:mm"
    }
    return DateTimeFormatter.ofPattern(pattern, Locale.US).format(at)
}

/** Before the phone has sent anything. */
@Composable
fun Waiting() {
    BoxWithConstraints(Modifier.fillMaxSize().background(Ink.black), contentAlignment = Alignment.Center) {
        val grid = Grid(maxWidth.value)
        Text("Open Voucher on your phone", color = Ink.muted, fontSize = grid.t(30), textAlign = TextAlign.Center,
            modifier = Modifier.padding(horizontal = grid.d(70)))
    }
}
