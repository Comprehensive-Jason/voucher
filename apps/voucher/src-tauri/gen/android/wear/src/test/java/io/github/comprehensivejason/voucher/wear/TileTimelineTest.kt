package io.github.comprehensivejason.voucher.wear

import io.github.comprehensivejason.voucher.watch.Glance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The Tile's two entries (a daytime default, and Curfew for its window), run
 * through the renderer's rule for which entry it draws (AndroidX
 * TilesTimelineCacheInternal.findTimelineEntryForTime: the shortest entry
 * whose [start, end) holds the time, else the default).
 */
class TileTimelineTest {
    private val start = 1_800_000_000L
    private val end = start + 8 * 3600
    private fun glance(starts: Long? = start, ends: Long? = end) = Glance(
        bank = 5, limit = 20, curfew = false, released = false, unlockEndsAt = null, unlockMinutes = 15,
        curfewEnd = "06:00", goalDone = 0, goalTarget = 3, streak = 0, sources = emptyList(),
        curfewStartsAt = starts, curfewEndsAt = ends,
    )

    /** Whether the Tile, built at [builtAt], shows the Curfew ring at [shownAt]. */
    private fun night(builtAt: Long, shownAt: Long): Boolean {
        val g = glance()
        val window = BankTileService.curfewWindow(g, builtAt)!!
        val (from, to) = window.first * 1000 to (window.last + 1) * 1000
        val drawnAt = if (shownAt * 1000 in from until to) window.first else window.last + 1
        return g.curfewAt(drawnAt)
    }

    @Test
    fun builtBeforeCurfewItChangesAtBothEdges() {
        val built = start - 3600
        assertEquals(false, night(built, start - 1))
        assertEquals(true, night(built, start))
        assertEquals(true, night(built, end - 1))
        assertEquals(false, night(built, end))
        assertEquals(false, night(built, end + 3600))
    }

    @Test
    fun builtInCurfewItEndsOnTime() {
        val built = start + 3600
        assertEquals(true, night(built, built))
        assertEquals(true, night(built, end - 1))
        assertEquals(false, night(built, end))
    }

    @Test
    fun noWindowWhenItsOverOrUnknown() {
        assertNull(BankTileService.curfewWindow(glance(), end))
        assertNull(BankTileService.curfewWindow(glance(starts = null, ends = null), start))
    }
}
