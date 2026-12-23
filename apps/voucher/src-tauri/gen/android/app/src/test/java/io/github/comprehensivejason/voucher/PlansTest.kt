package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PlansTest {
    @Test
    fun aReadingAtThePlaceOrWithinReachChecksIn() {
        assertTrue(Plans.reaches(0f, 5f))
        assertTrue(Plans.reaches(200f, 0f))
        // A rougher reading reaches as far as it could be off.
        assertTrue(Plans.reaches(260f, 80f))
    }

    @Test
    fun aReadingFarAwayOrTooRoughDoesNot() {
        // Across the bay: about 55 km.
        assertFalse(Plans.reaches(55_000f, 5f))
        assertFalse(Plans.reaches(206f, 5f))
        // Too rough to tell one block from the next, even if it lands on the place.
        assertFalse(Plans.reaches(0f, 400f))
    }

    private val h = 3_600_000L
    private fun event(id: Long, begin: Long, hours: Double, place: String = "1 Main St") =
        Plans.Event(id, begin, begin + (hours * h).toLong(), place)

    @Test
    fun aPlanJustAfterAMovedDayTurnCountsOnOneDayOnly() {
        // Yesterday ran 07:00 to 07:00; today starts at 06:00. A plan at 06:05 is today's.
        val today6 = 30 * h
        val plan = event(1, today6 + 300_000, 0.5)
        val checked = setOf(plan.key)
        val now = today6 + 2 * h
        val yesterday = Plans.minutes(listOf(plan), checked, emptyMap(), today6 - 23 * h, today6, now).first
        val today = Plans.minutes(listOf(plan), checked, emptyMap(), today6, today6 + 24 * h, now).first
        assertEquals(0, yesterday)
        assertEquals(30, today)
    }

    @Test
    fun aCountedPlanStaysCountedWhenItsEventIsDeleted() {
        val dinner = event(1, 18 * h, 1.0)
        val (first, fresh) = Plans.minutes(listOf(dinner), setOf(dinner.key), emptyMap(), 0, 24 * h, 20 * h)
        assertEquals(60, first)
        // Dinner deleted from the calendar; a later coffee ends. The total grows, so it pays.
        val coffee = event(2, 21 * h, 0.5)
        val second = Plans.minutes(listOf(coffee), setOf(dinner.key, coffee.key), fresh, 0, 24 * h, 22 * h).first
        assertEquals(90, second)
    }

    @Test
    fun aPlanMovedToAnotherPlaceNeedsANewCheckIn() {
        val there = event(1, 18 * h, 1.0, "1 Main St")
        val moved = there.copy(place = "9 Elm St")
        assertEquals(0, Plans.minutes(listOf(moved), setOf(there.key), emptyMap(), 0, 24 * h, 20 * h).first)
        assertEquals(60, Plans.minutes(listOf(there.copy(place = " 1 MAIN ST ")), setOf(there.key), emptyMap(), 0, 24 * h, 20 * h).first)
    }

    @Test
    fun aPlanStillRunningOrNotCheckedInCountsNothing() {
        val plan = event(1, 18 * h, 2.0)
        assertEquals(0, Plans.minutes(listOf(plan), setOf(plan.key), emptyMap(), 0, 24 * h, 19 * h).first)
        assertEquals(0, Plans.minutes(listOf(plan), emptySet(), emptyMap(), 0, 24 * h, 21 * h).first)
    }
}
