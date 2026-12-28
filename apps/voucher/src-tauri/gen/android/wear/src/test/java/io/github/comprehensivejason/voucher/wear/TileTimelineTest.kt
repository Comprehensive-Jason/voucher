package io.github.comprehensivejason.voucher.wear

import io.github.comprehensivejason.voucher.watch.Glance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The Tile's entries (a daytime default, and Curfew's steps for its window), run
 * through the renderer's rule for which entry it draws (AndroidX
 * TilesTimelineCacheInternal.findTimelineEntryForTime: the shortest entry
 * whose [start, end) holds the time, else the default).
 */
class TileTimelineTest {
    private val start = 1_800_000_000L
    private val end = start + 8 * 3600
    private fun glance(starts: Long? = start, ends: Long? = end, unlockEndsAt: Long? = null) = Glance(
        bank = 5, limit = 20, curfew = false, released = false, unlockEndsAt = unlockEndsAt, unlockMinutes = 15,
        curfewEnd = "06:00", goalDone = 0, goalTarget = 3, streak = 0, sources = emptyList(),
        curfewStartsAt = starts, curfewEndsAt = ends,
    )

    /** Whether the Tile, built at [builtAt], shows the Curfew picture at [shownAt]. */
    private fun night(builtAt: Long, shownAt: Long) = glance().curfewAt(drawnAsOf(builtAt, shownAt))

    /** The moment the Tile, built at [builtAt], is drawn as of at [shownAt]. */
    private fun drawnAsOf(builtAt: Long, shownAt: Long, g: Glance = glance()): Long {
        val entries = BankTileService.entries(g, builtAt)
        val drawn = entries.filter { (_, valid) -> valid != null && shownAt in valid }.minByOrNull { it.second!!.count() }
            ?: entries.single { it.second == null }
        return drawn.first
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
    fun theRingFillsInStepsWithThePhoneAway() {
        val built = start - 3600
        assertEquals(start, drawnAsOf(built, start + 14 * 60))
        assertEquals(start + 15 * 60, drawnAsOf(built, start + 15 * 60))
        assertEquals(0f, glance().curfewDone(drawnAsOf(built, start + 14 * 60)), 0f)
        assertEquals(0.5f, glance().curfewDone(drawnAsOf(built, start + 4 * 3600)), 0f)
        assertEquals(end - 15 * 60, drawnAsOf(built, end - 1))
        // Built partway through, it starts with the step that's running.
        assertEquals(start + 4 * 3600, drawnAsOf(start + 4 * 3600 + 60, start + 4 * 3600 + 60))
    }

    @Test
    fun aCurfewOfAnOddLengthEndsOnTime() {
        val g = glance(ends = start + 20 * 60)
        assertEquals(start + 15 * 60, drawnAsOf(start, start + 20 * 60 - 1, g))
        assertEquals(start + 20 * 60, drawnAsOf(start, start + 20 * 60, g))
    }

    @Test
    fun noWindowWhenItsOverOrUnknown() {
        assertNull(BankTileService.curfewWindow(glance(), end))
        assertNull(BankTileService.curfewWindow(glance(starts = null, ends = null), start))
    }

    /** The picture the Tile, built at [builtAt], shows at [shownAt]. */
    private fun time(builtAt: Long, shownAt: Long, g: Glance = glance()) = BankTileService.time(g, drawnAsOf(builtAt, shownAt, g))

    @Test
    fun aVoucherThatNoLongerFitsBeforeCurfewStopsPromisingItsLength() {
        val built = start - 3600
        assertEquals(TileArt.Time.DAY, time(built, start - 15 * 60))
        assertEquals(TileArt.Time.LATE, time(built, start - 15 * 60 + 1))
        assertEquals(TileArt.Time.LATE, time(built, start - 1))
        assertEquals(TileArt.Time.NIGHT, time(built, start))
        // Built inside it, and once Curfew is over.
        assertEquals(TileArt.Time.LATE, time(start - 60, start - 60))
        assertEquals(TileArt.Time.DAY, time(built, end))
    }

    @Test
    fun aRunningUnlockThatEndsCloseToCurfewLeavesNoRoomForAFullOne() {
        val built = start - 3600
        assertEquals(TileArt.Time.LATE, time(built, built, glance(unlockEndsAt = start - 10 * 60)))
        assertEquals(TileArt.Time.DAY, time(built, built, glance(unlockEndsAt = start - 15 * 60)))
    }

    @Test
    fun aSickDayThatHasTornItsMostSaysSoUntilItsOver() {
        val g = glance().copy(sickLeft = 0)
        val built = start - 3600
        assertEquals(TileArt.Time.SICK, time(built, built, g))
        assertEquals(TileArt.Time.SICK, time(built, start - 1, g))
        assertEquals(TileArt.Time.NIGHT, time(built, start, g))
        assertEquals(TileArt.Time.DAY, time(built, end, g))
        assertEquals(TileArt.Time.DAY, time(built, built, glance().copy(sickLeft = 1)))
    }
}
