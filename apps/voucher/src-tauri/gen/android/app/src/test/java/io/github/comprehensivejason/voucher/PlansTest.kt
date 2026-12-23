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
        val yesterday = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), today6 - 23 * h, today6, now).first
        val today = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), today6, today6 + 24 * h, now).first
        assertEquals(0, yesterday)
        assertEquals(30, today)
    }

    @Test
    fun aCountedPlanStaysCountedWhenItsEventIsDeleted() {
        val dinner = event(1, 18 * h, 1.0)
        val (first, fresh) = Plans.minutes(listOf(dinner), setOf(dinner.key), emptyMap(), emptySet(), 0, 24 * h, 20 * h)
        assertEquals(60, first)
        // Dinner deleted from the calendar; a later coffee ends. The total grows, so it pays.
        val coffee = event(2, 21 * h, 0.5)
        val second = Plans.minutes(listOf(coffee), setOf(dinner.key, coffee.key), fresh, emptySet(), 0, 24 * h, 22 * h).first
        assertEquals(90, second)
    }

    @Test
    fun aPlanMovedToAnotherPlaceNeedsANewCheckIn() {
        val there = event(1, 18 * h, 1.0, "1 Main St")
        val moved = there.copy(place = "9 Elm St")
        assertEquals(0, Plans.minutes(listOf(moved), setOf(there.key), emptyMap(), emptySet(), 0, 24 * h, 20 * h).first)
        assertEquals(60, Plans.minutes(listOf(there.copy(place = " 1 MAIN ST ")), setOf(there.key), emptyMap(), emptySet(), 0, 24 * h, 20 * h).first)
    }

    @Test
    fun aPlanStillRunningOrNotCheckedInCountsNothing() {
        val plan = event(1, 18 * h, 2.0)
        assertEquals(0, Plans.minutes(listOf(plan), setOf(plan.key), emptyMap(), emptySet(), 0, 24 * h, 19 * h).first)
        assertEquals(0, Plans.minutes(listOf(plan), emptySet(), emptyMap(), emptySet(), 0, 24 * h, 21 * h).first)
    }

    @Test
    fun aPlanCountedOnYesterdayDoesntCountAgainWhenTodayStartsEarlier() {
        // 05:05 to 05:35 counted on yesterday (its Day ran to 06:00); then Curfew's end
        // moves to 05:00, so today's window starts before the plan did.
        val five = 29 * h
        val plan = event(1, five + 300_000, 0.5)
        val checked = setOf(plan.key)
        val (y, fresh) = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), five - 23 * h, five + h, five + h)
        assertEquals(30, y)
        val today = Plans.minutes(listOf(plan), checked, emptyMap(), fresh.keys, five, five + 24 * h, five + 2 * h).first
        assertEquals(0, today)
    }

    @Test
    fun aPlanBetweenTheOldAndNewDayTurnStillCountsOnce() {
        // Curfew's end moves from 06:00 to 07:00: yesterday runs up to when today
        // actually began (07:00), so a 06:15 plan counts on yesterday.
        val six = 30 * h
        val plan = event(1, six + 15 * 60_000, 2.25)
        val checked = setOf(plan.key)
        val now = six + 3 * h
        val (y, fresh) = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), six - 24 * h, six + h, now)
        assertEquals(135, y)
        assertEquals(0, Plans.minutes(listOf(plan), checked, emptyMap(), fresh.keys, six + h, six + 25 * h, now).first)
    }

    @Test
    fun twoDevicesFileAPlanOnTheSameDayWhenCurfewsEndMovesEarlier() {
        // Yesterday ended at 06:00; today starts at 05:00. Both devices checked in to 05:05 to 05:35.
        val six = 30 * h
        val five = six - h
        val plan = event(1, five + 300_000, 0.5)
        val checked = setOf(plan.key)
        // The phone, at 05:40 while yesterday still ran, files it on yesterday.
        val phone = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), six - 24 * h, six, five + 40 * 60_000).first
        // The tablet, offline until 07:00 and with nothing counted, splits the Days at the same turn.
        val turn = Plans.turn(six, five)
        val tabletYesterday = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), six - 24 * h, turn, six + h).first
        val tabletToday = Plans.minutes(listOf(plan), checked, emptyMap(), emptySet(), turn, five + 24 * h, six + h).first
        assertEquals(30, phone)
        assertEquals(30, tabletYesterday)
        assertEquals(0, tabletToday)
    }
}
