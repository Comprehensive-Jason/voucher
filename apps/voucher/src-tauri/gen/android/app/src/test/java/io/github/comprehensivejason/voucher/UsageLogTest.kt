package io.github.comprehensivejason.voucher

import android.app.usage.UsageEvents
import io.github.comprehensivejason.voucher.UsageLog.Event
import io.github.comprehensivejason.voucher.UsageLog.ForegroundSpan
import org.junit.Assert.assertEquals
import org.junit.Test

class UsageLogTest {
    private val min = 60_000L
    /** The window the foreground spans are read for. */
    private val start = 60 * min
    private val end = 120 * min
    private fun log(vararg at: Long) = at.map { Event(1, "app", "", it) }
    private fun times(events: List<Event>) = events.map { it.at }
    private fun resumed(pkg: String, at: Long) = Event(UsageEvents.Event.ACTIVITY_RESUMED, pkg, "", at)
    private fun paused(pkg: String, at: Long) = Event(UsageEvents.Event.ACTIVITY_PAUSED, pkg, "", at)
    private fun screenOff(at: Long) = Event(UsageEvents.Event.SCREEN_NON_INTERACTIVE, "android", "", at)
    private fun shutdown(at: Long) = Event(UsageEvents.Event.DEVICE_SHUTDOWN, "android", "", at)
    private fun startup(at: Long) = Event(UsageEvents.Event.DEVICE_STARTUP, "android", "", at)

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

    @Test
    fun openedBeforeAndStillInFrontCountsFromWindowStart() {
        val events = listOf(resumed("a", 50 * min), paused("a", 80 * min))
        assertEquals(
            listOf(ForegroundSpan("a", 60 * min, 80 * min, openedAt = 50 * min)),
            UsageLog.foregroundSpans(events, null, start, end, now = end),
        )
        // Still open when the log is read: stops at now, not to.
        assertEquals(
            listOf(ForegroundSpan("a", 60 * min, 75 * min, openedAt = 50 * min)),
            UsageLog.foregroundSpans(listOf(resumed("a", 50 * min)), null, start, end, now = 75 * min),
        )
    }

    @Test
    fun openedAndPausedBeforeWindowCountsNothing() {
        val events = listOf(resumed("a", 40 * min), paused("a", 55 * min))
        assertEquals(emptyList<ForegroundSpan>(), UsageLog.foregroundSpans(events, null, start, end, now = end))
        // A later resume inside the window still counts normally.
        val withLater = events + listOf(resumed("a", 70 * min), paused("a", 75 * min))
        assertEquals(
            listOf(ForegroundSpan("a", 70 * min, 75 * min, openedAt = 70 * min)),
            UsageLog.foregroundSpans(withLater, null, start, end, now = end),
        )
    }

    @Test
    fun screenOffOrShutdownBeforeWindowCountsNothing() {
        assertEquals(
            emptyList<ForegroundSpan>(),
            UsageLog.foregroundSpans(listOf(resumed("a", 40 * min), screenOff(55 * min)), null, start, end, now = end),
        )
        assertEquals(
            emptyList<ForegroundSpan>(),
            UsageLog.foregroundSpans(listOf(resumed("a", 40 * min), shutdown(55 * min)), null, start, end, now = end),
        )
        assertEquals(
            emptyList<ForegroundSpan>(),
            UsageLog.foregroundSpans(listOf(resumed("a", 40 * min), startup(55 * min)), null, start, end, now = end),
        )
    }

    @Test
    fun switchFromOneAppToAnotherBeforeWindowCountsOnlyTheSecond() {
        val events = listOf(resumed("a", 40 * min), resumed("b", 50 * min), paused("b", 80 * min))
        assertEquals(
            listOf(ForegroundSpan("b", 60 * min, 80 * min, openedAt = 50 * min)),
            UsageLog.foregroundSpans(events, null, start, end, now = end),
        )
    }

    @Test
    fun filterSetOfPackagesRespectsSwitchesBeforeWindow() {
        val events = listOf(resumed("a", 40 * min), resumed("b", 50 * min), paused("b", 80 * min))
        // "a" was replaced by unfiltered "b" before the window, so "a" counts nothing.
        assertEquals(emptyList<ForegroundSpan>(), UsageLog.foregroundSpans(events, setOf("a"), start, end, now = end))
        // Filtered "b" replaced unfiltered "a" before the window, so "b" counts from window start.
        assertEquals(
            listOf(ForegroundSpan("b", 60 * min, 80 * min, openedAt = 50 * min)),
            UsageLog.foregroundSpans(events, setOf("b"), start, end, now = end),
        )
    }

    @Test
    fun nothingBeforeWindowCountsOnlyInWindowSpans() {
        assertEquals(emptyList<ForegroundSpan>(), UsageLog.foregroundSpans(emptyList(), null, start, end, now = end))
        val events = listOf(resumed("a", 65 * min), paused("a", 75 * min))
        assertEquals(
            listOf(ForegroundSpan("a", 65 * min, 75 * min, openedAt = 65 * min)),
            UsageLog.foregroundSpans(events, null, start, end, now = end),
        )
    }

    @Test
    fun anAppsScreensInARowAreOneStretch() {
        // Two of its screens, half a second apart; then another app, and back.
        val spans = listOf(
            ForegroundSpan("a", 0, min, openedAt = 0), ForegroundSpan("a", min + 500, 2 * min, openedAt = min + 500),
            ForegroundSpan("b", 2 * min, 3 * min, openedAt = 2 * min), ForegroundSpan("a", 3 * min, 4 * min, openedAt = 3 * min),
        )
        assertEquals(listOf("a" to (0L to 2 * min), "b" to (2 * min to 3 * min), "a" to (3 * min to 4 * min)),
            UsageLog.joined(spans).map { it.pkg to (it.start to it.end) })
    }
}
