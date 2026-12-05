package io.github.comprehensivejason.voucher

import io.github.comprehensivejason.voucher.Presence.Window
import org.junit.Assert.assertEquals
import org.junit.Test

class PresenceTest {
    private val min = 60_000L

    private fun present(start: Long, end: Long, windows: List<Window>, since: Long? = 0L): List<Pair<Long, Long>> {
        val out = mutableListOf<Pair<Long, Long>>()
        Presence.clip(start, end, windows, since) { a, b -> out.add(a to b) }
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
}
