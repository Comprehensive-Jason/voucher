package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Test

class UsageLogTest {
    private fun log(vararg at: Long) = at.map { UsageLog.Event(1, "app", "", it) }
    private fun times(events: List<UsageLog.Event>) = events.map { it.at }

    @Test
    fun addsWhatCameAfterAndReadsTheEndAgain() {
        // Read up to 100 and again from 60: the event at 90 comes back, once, with one logged late at 80.
        assertEquals(listOf(10L, 50L, 80L, 90L, 120L), times(UsageLog.join(log(10, 50, 90), from = 0, again = 60, newer = log(80, 90, 120))))
    }

    @Test
    fun dropsWhatTheDayNoLongerReaches() {
        assertEquals(listOf(50L, 120L), times(UsageLog.join(log(10, 50, 90), from = 40, again = 60, newer = log(120))))
    }

    @Test
    fun anEventWhereTheNewReadStartsIsCountedOnce() {
        assertEquals(listOf(10L, 60L), times(UsageLog.join(log(10, 60), from = 0, again = 60, newer = log(60))))
    }
}
