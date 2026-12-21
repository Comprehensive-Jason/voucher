package io.github.comprehensivejason.voucher

import io.github.comprehensivejason.voucher.Presence.Window
import org.junit.Assert.assertEquals
import org.junit.Test

class ListeningTest {
    private val min = 60_000L
    private fun w(from: Int, to: Int) = Window(from * min, to * min)

    @Test
    fun soundNotedEvery30SecondsMakesOneStretch() {
        var s = Listening.extend(emptyList(), 0)
        for (t in 1..6) s = Listening.extend(s, t * Listening.TICK_MS)
        assertEquals(listOf(Window(0, 3 * min)), s)
        // A pause longer than a missed tick starts another.
        assertEquals(listOf(Window(0, 3 * min), Window(5 * min, 5 * min)), Listening.extend(s, 5 * min))
        // A note from before the last stretch changes nothing.
        assertEquals(s, Listening.extend(s, -min))
    }

    @Test
    fun setOperations() {
        assertEquals(listOf(w(0, 10), w(12, 15)), Listening.union(listOf(w(5, 10), w(0, 6), w(12, 15), w(13, 14), w(20, 20))))
        assertEquals(listOf(w(5, 10), w(12, 13)), Listening.intersect(listOf(w(0, 10), w(12, 20)), listOf(w(5, 13))))
        assertEquals(listOf(w(0, 5), w(8, 10), w(30, 40)), Listening.subtract(listOf(w(0, 10), w(20, 40)), listOf(w(5, 8), w(15, 30))))
        assertEquals(emptyList<Window>(), Listening.subtract(listOf(w(0, 10)), listOf(w(0, 10))))
    }

    @Test
    fun laterServiceWinsOnlyTheOverlap() {
        val running = mapOf("reader" to listOf(w(0, 30)), "player" to listOf(w(20, 40)))
        assertEquals(mapOf("reader" to listOf(w(0, 20)), "player" to listOf(w(20, 40))), Listening.exclusive(running))
    }

    @Test
    fun earlierServiceResumesAfterANestedWindow() {
        val running = mapOf("a" to listOf(w(0, 60)), "b" to listOf(w(10, 20)))
        assertEquals(mapOf("a" to listOf(w(0, 10), w(20, 60)), "b" to listOf(w(10, 20))), Listening.exclusive(running))
    }

    @Test
    fun threeSourcesSkipAServiceThatEndedDuringTheOverlap() {
        val running = mapOf("a" to listOf(w(0, 60)), "b" to listOf(w(10, 30)), "c" to listOf(w(20, 40)))
        assertEquals(mapOf("a" to listOf(w(0, 10), w(40, 60)), "b" to listOf(w(10, 20)), "c" to listOf(w(20, 40))),
            Listening.exclusive(running))
    }

    @Test
    fun separateWindowsStayTheSame() {
        val running = mapOf("a" to listOf(w(0, 10), w(25, 30)), "b" to listOf(w(10, 20)))
        assertEquals(running, Listening.exclusive(running))
    }

    @Test
    fun equalStartsGoToTheLowestIdRegardlessOfInputOrder() {
        val a = "a" to listOf(w(0, 10))
        val b = "b" to listOf(w(0, 20))
        val expected = mapOf(a, "b" to listOf(w(10, 20)))
        assertEquals(expected, Listening.exclusive(mapOf(a, b)))
        assertEquals(expected, Listening.exclusive(mapOf(b, a)))
    }

    @Test
    fun startsBeforeTheReportStillDecideWhoEarns() {
        val running = mapOf("a" to listOf(w(0, 60)), "b" to listOf(w(10, 30)))
        assertEquals(mapOf("a" to listOf(w(30, 60)), "b" to listOf(w(20, 30))), Listening.exclusive(running, 20 * min))
    }

    @Test
    fun anotherAppInTheSameSourceCanTakeBackTheOverlap() {
        val running = mapOf("a" to listOf(w(0, 60), w(20, 40)), "b" to listOf(w(10, 50)))
        assertEquals(mapOf("a" to listOf(w(0, 10), w(20, 40), w(50, 60)), "b" to listOf(w(10, 20), w(40, 50))),
            Listening.exclusive(running))
    }

    @Test
    fun countsOnlyWhileTheServiceRunsAndSoundPlays() {
        // Read-aloud running 0 to 60, sound from 10 (a paused start) to 50.
        assertEquals(listOf(w(10, 50)), Listening.spans(listOf(w(0, 60)), listOf(w(10, 50)), emptyList(), Long.MAX_VALUE))
        // Music from another app while the reader's service is off counts nothing.
        assertEquals(emptyList<Window>(), Listening.spans(emptyList(), listOf(w(0, 60)), emptyList(), Long.MAX_VALUE))
    }

    @Test
    fun whatIsInFrontWinsSoNothingCountsTwice() {
        // Listening 0 to 60 while a Distraction is in front 10 to 20 and another focus app 30 to 40.
        assertEquals(listOf(w(0, 10), w(20, 30), w(40, 60)),
            Listening.spans(listOf(w(0, 60)), listOf(w(0, 60)), listOf(w(10, 20), w(30, 40)), Long.MAX_VALUE))
    }

    @Test
    fun stopsAtCurfew() {
        // A book left playing from 22:30 past a 23:00 Curfew counts 30 minutes.
        assertEquals(listOf(w(0, 30)), Listening.spans(listOf(w(0, 480)), listOf(w(0, 480)), emptyList(), 30 * min))
    }
}
