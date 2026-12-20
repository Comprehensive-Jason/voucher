package io.github.comprehensivejason.voucher

import io.github.comprehensivejason.voucher.Presence.Window
import org.junit.Assert.assertEquals
import org.junit.Test

class PresenceTest {
    private val min = 60_000L

    private fun present(start: Long, end: Long, windows: List<Window>, since: Long? = 0L, openedAt: Long = start): List<Pair<Long, Long>> {
        val out = mutableListOf<Pair<Long, Long>>()
        Presence.clip(start, end, windows, since, openedAt) { a, b -> out.add(a to b) }
        return out
    }

    @Test
    fun inputsCloseTogetherMakeOneWindow() {
        var w = Presence.add(emptyList(), 0)
        w = Presence.add(w, 1 * min)
        w = Presence.add(w, 2 * min)
        assertEquals(listOf(Window(0, 5 * min)), w)
        // An input inside the window that doesn't reach past its end changes nothing.
        assertEquals(w, Presence.add(w, 1 * min))
        // One after the window ends starts another.
        assertEquals(listOf(Window(0, 5 * min), Window(9 * min, 12 * min)), Presence.add(w, 9 * min))
    }

    @Test
    fun touchesJoinOnlyWhenHalfAMinuteApart() {
        var w = Presence.add(emptyList(), 0, Presence.TOUCH_MS)
        w = Presence.add(w, 20_000, Presence.TOUCH_MS)
        w = Presence.add(w, 2 * min, Presence.TOUCH_MS)
        assertEquals(listOf(Window(0, 50_000), Window(2 * min, 2 * min + 30_000)), w)
    }

    @Test
    fun anAppLeftOpenStopsCountingThreeMinutesAfterTheLastInput() {
        // Opened at 0, tapped at 2 minutes, then left open until 30.
        assertEquals(listOf(0L to 5 * min), present(0, 30 * min, listOf(Window(2 * min, 5 * min))))
    }

    @Test
    fun openingTheAppCountsAsAnInput() {
        assertEquals(listOf(10 * min to 13 * min), present(10 * min, 30 * min, emptyList()))
    }

    @Test
    fun comingBackCountsAgain() {
        val windows = listOf(Window(0, 3 * min), Window(20 * min, 24 * min))
        assertEquals(listOf(0L to 3 * min, 20 * min to 24 * min), present(0, 30 * min, windows))
    }

    @Test
    fun aSpanEndingEarlyIsCutAtItsEnd() {
        assertEquals(listOf(0L to 2 * min), present(0, 2 * min, listOf(Window(0, 10 * min))))
    }

    @Test
    fun timeBeforeTheServiceWasWatchingCountsInFull() {
        assertEquals(listOf(0L to 15 * min, 20 * min to 23 * min), present(0, 30 * min, listOf(Window(20 * min, 23 * min)), since = 15 * min))
    }

    @Test
    fun beforeTheServiceEverRanEverythingCounts() {
        assertEquals(listOf(0L to 30 * min), present(0, 30 * min, emptyList(), since = null))
    }

    @Test
    fun aSpanContinuingAcrossADayBoundaryGetsNoFreshThreeMinutes() {
        // Opened at 05:50, left idle across 06:00 until 06:20: today earns nothing.
        assertEquals(emptyList<Pair<Long, Long>>(), present(10 * min, 30 * min, emptyList(), openedAt = 0))
        // Tapped at 05:59 (present until 06:02): today earns only 06:00 to 06:02.
        assertEquals(
            listOf(10 * min to 12 * min),
            present(10 * min, 30 * min, listOf(Window(9 * min, 12 * min)), openedAt = 0),
        )
    }

    @Test
    fun openingRightBeforeADayBoundarySplitsItsThreeMinutesOnce() {
        // Opened at 05:59 with no later input: yesterday gets 05:59 to 06:00, today gets 06:00 to 06:02.
        assertEquals(listOf(9 * min to 10 * min), present(9 * min, 10 * min, emptyList(), openedAt = 9 * min))
        assertEquals(listOf(10 * min to 12 * min), present(10 * min, 30 * min, emptyList(), openedAt = 9 * min))
    }
}
