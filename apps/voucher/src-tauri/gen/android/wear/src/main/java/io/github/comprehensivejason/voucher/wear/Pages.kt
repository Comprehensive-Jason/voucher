package io.github.comprehensivejason.voucher.wear

import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.input.rotary.onPreRotaryScrollEvent
import androidx.wear.compose.foundation.lazy.ScalingLazyListState
import androidx.wear.compose.foundation.lazy.rememberScalingLazyListState
import androidx.wear.compose.foundation.pager.PagerState
import androidx.wear.compose.foundation.pager.VerticalPager
import androidx.wear.compose.foundation.pager.rememberPagerState
import androidx.wear.compose.foundation.requestFocusOnHierarchyActive
import androidx.wear.compose.material3.AnimatedPage
import androidx.wear.compose.material3.VerticalPageIndicator
import androidx.wear.compose.material3.VerticalPagerScaffold
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** How far the bezel has to turn, in its scroll pixels, to change screens. */
private const val TURN = 48f

/**
 * The slip and Today as two screens, one above the other. A swipe or the
 * bezel snaps between them, as Wear OS's vertical pages do.
 *
 * The pager alone doesn't manage it, because Today is a list of its own: the
 * list keeps every drag, even at its top, and on the slip nothing holds the
 * bezel. So the bezel is handled here for both screens, and so is a drag down
 * at the top of Today ([pullBack]). [slip] gets the lambda that goes to Today (the Today line's tap).
 */
@Composable
fun Pages(slip: @Composable (toToday: () -> Unit) -> Unit, today: @Composable (list: ScalingLazyListState) -> Unit) {
    val pages = rememberPagerState(pageCount = { 2 })
    // Opens at the top, the heading first.
    val list = rememberScalingLazyListState(initialCenterItemIndex = 0)
    val scope = rememberCoroutineScope()
    val turned = remember { floatArrayOf(0f) }
    LaunchedEffect(pages.currentPage) { turned[0] = 0f }

    Box(
        Modifier
            .fillMaxSize()
            .onPreRotaryScrollEvent { e ->
                val by = e.verticalScrollPixels
                val onSlip = pages.currentPage == 0
                val atTop = !list.canScrollBackward
                when {
                    // On the slip, turning down goes to Today; turning up does nothing.
                    onSlip -> {
                        turned[0] = (turned[0] + by).coerceAtLeast(0f)
                        if (turned[0] > TURN) { turned[0] = 0f; scope.launch { pages.animateScrollToPage(1) } }
                        true
                    }
                    // At the top of Today, turning up goes back to the slip.
                    atTop && by < 0 -> {
                        turned[0] += by
                        if (turned[0] < -TURN) { turned[0] = 0f; scope.launch { pages.animateScrollToPage(0) } }
                        true
                    }
                    // Anywhere else Today's list scrolls itself.
                    else -> { turned[0] = 0f; false }
                }
            }
            .pullBack(pages, atTop = { !list.canScrollBackward }, scope),
    ) {
        VerticalPagerScaffold(
            pagerState = pages,
            // The page dots and Today's scroll bar share the right edge, so the dots
            // show only while the slip is the current screen.
            pageIndicator = { if (pages.currentPage == 0) VerticalPageIndicator(pages) },
        ) {
            VerticalPager(state = pages, rotaryScrollableBehavior = null) { page ->
                AnimatedPage(page, pages) {
                    // The slip holds the bezel only while it's the front screen: behind "Why now?", mid-swipe, it must not take it.
                    if (page == 0) Box(Modifier.fillMaxSize().requestFocusOnHierarchyActive().focusable()) {
                        slip { scope.launch { pages.animateScrollToPage(1) } }
                    }
                    else today(list)
                }
            }
        }
    }
}

/**
 * At the top of Today, a drag down pulls the pager back toward the slip, with
 * the page following the finger, then snaps to whichever screen is nearer (or
 * the one a flick points at) when the finger lifts. It watches the finger from
 * outside the pager, because inside it the coordinates move with the page and
 * the drag would seem to stop as soon as the page follows it. A drag that
 * starts by scrolling the list up is left to the list.
 */
private fun Modifier.pullBack(pages: PagerState, atTop: () -> Boolean, scope: CoroutineScope): Modifier =
    pointerInput(pages) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            if (pages.currentPage != 1 || pages.isScrollInProgress || !atTop()) return@awaitEachGesture
            val slop = viewConfiguration.touchSlop
            val velocity = VelocityTracker()
            velocity.addPosition(down.uptimeMillis, down.position)
            var last = down.position.y
            var moved = 0f
            var pulled = 0f
            var pulling = false
            while (true) {
                val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                velocity.addPosition(change.uptimeMillis, change.position)
                val dy = change.position.y - last
                last = change.position.y
                if (!change.pressed) break
                if (!pulling) {
                    moved += dy
                    if (moved < -slop) return@awaitEachGesture // scrolling the list up: the list's
                    if (moved > slop) pulling = true else continue
                }
                val by = maxOf(dy, -pulled)
                pages.dispatchRawDelta(-by)
                pulled += by
                change.consume()
            }
            if (pulling) {
                val back = pulled > size.height / 4 || velocity.calculateVelocity().y > 800f
                scope.launch { pages.animateScrollToPage(if (back) 0 else 1) }
            }
        }
    }
