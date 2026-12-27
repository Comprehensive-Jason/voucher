package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PlansTest {
    @Test
    fun onlyAnAnsweredLookupCanRuleOutThePlace() {
        val (text, reason) = placeMiss("Park", null)
        assertEquals("lookup-failed", reason)
        assertTrue(text.contains("Try again"))
        assertEquals("place-not-found", placeMiss("Park", emptyList()).second)
    }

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
    fun onlyCheckedInPlansThatHaveEndedAndWerentTakenAreSent() {
        val dinner = event(1, 18 * h, 1.0)
        val coffee = event(2, 21 * h, 0.5)
        val lunch = event(3, 12 * h, 1.0)
        val checked = setOf(dinner.checkIn(18 * h), coffee.checkIn(21 * h))
        // At 20:00 dinner has ended; coffee hasn't begun; lunch was never checked in.
        assertEquals(listOf(dinner), Plans.due(listOf(dinner, coffee, lunch), checked, emptySet(), 20 * h))
        // Once the Ledger took dinner, only coffee is left, after it ends.
        assertEquals(listOf(coffee), Plans.due(listOf(dinner, coffee, lunch), checked, setOf(dinner.ledgerId), 22 * h))
    }

    @Test
    fun aPlanHasOneLedgerIdOnEveryDevice() {
        // The phone and the tablet number their copies of an event differently.
        val onPhone = event(17, 18 * h, 1.0, "1 Main St")
        val onTablet = event(402, 18 * h, 1.0, " 1 main st ")
        assertEquals(onPhone.ledgerId, onTablet.ledgerId)
        // Another time or place is another plan.
        assertNotEquals(onPhone.ledgerId, event(17, 19 * h, 1.0).ledgerId)
        assertNotEquals(onPhone.ledgerId, event(17, 18 * h, 1.0, "9 Elm St").ledgerId)
    }

    @Test
    fun aPlanMovedToAnotherPlaceNeedsANewCheckIn() {
        val there = event(1, 18 * h, 1.0, "1 Main St")
        val moved = there.copy(place = "9 Elm St")
        assertEquals(emptyList<Plans.Event>(), Plans.due(listOf(moved), setOf(there.checkIn(18 * h)), emptySet(), 20 * h))
    }

    @Test
    fun theLookupSearchesABoxAboutTwentyFiveKilometersAroundTheReading() {
        val (south, west, north, east) = Plans.near(37.87, -122.27, 25.0)
        assertEquals(0.45, north - south, 0.01)
        // A degree of longitude is shorter away from the equator, so the box is wider in degrees.
        assertEquals(0.45 / Math.cos(Math.toRadians(37.87)), east - west, 0.01)
        assertTrue(south < 37.87 && 37.87 < north && west < -122.27 && -122.27 < east)
    }

    @Test
    fun theSearchAreaShowsOnlyTheRoughArea() {
        assertEquals(37.9, Plans.rough(37.8716), 1e-9)
        assertEquals(-122.3, Plans.rough(-122.2727), 1e-9)
        // Rounding moves the centre at most about 8 km, well inside the 25 km search.
        val (south, west, north, east) = Plans.near(Plans.rough(37.8716), Plans.rough(-122.2727), Plans.SEARCH_KM)
        assertTrue(south < 37.8716 && 37.8716 < north && west < -122.2727 && -122.2727 < east)
    }

    @Test
    fun everyChosenCalendarIsReadAndOtherMembersAreNot() {
        val cals = Plans.calendarsOf(listOf("cal:me@example.com|Plans", "cal:me@example.com|Friends | Family", "site:example.com", "cal:broken"))
        assertEquals(setOf("me@example.com" to "Plans", "me@example.com" to "Friends | Family"), cals)
    }

    @Test
    fun eachChosenCalendarEarnsUnlessAnotherSharesItsName() {
        val rows = listOf(
            Triple(1L, "me@example.com", "Plans"),
            Triple(2L, "me@example.com", "Friends"),
            Triple(3L, "me@example.com", "Friends"),
            Triple(4L, "other@example.com", "Plans"),
            Triple(5L, "me@example.com", "Work"),
        )
        val cals = setOf("me@example.com" to "Plans", "me@example.com" to "Friends", "other@example.com" to "Plans")
        assertEquals(setOf(1L, 4L), Plans.chosenIds(rows, cals))
    }

    @Test
    fun aPlanOnTwoChosenCalendarsIsOnePlanWhicheverOrderTheyComeIn() {
        val a = event(7, 10 * h, 2.0)
        val b = event(3, 10 * h, 2.0)
        val other = event(9, 14 * h, 1.0)
        assertEquals(listOf(b, other), Plans.oncePerPlan(listOf(a, other, b)))
        assertEquals(listOf(b, other), Plans.oncePerPlan(listOf(other, b, a)))
    }

    @Test
    fun aCheckInAtOneCalendarsCopyCountsForTheOtherCopy() {
        // Checked in at event 7; later the same plan also turns up as event 3 on another chosen calendar.
        val checkedAt = event(7, 18 * h, 1.0)
        val standsFor = event(3, 18 * h, 1.0, " 1 MAIN ST")
        assertEquals(listOf(standsFor), Plans.due(listOf(standsFor), setOf(checkedAt.checkIn(18 * h)), emptySet(), 20 * h))
        // Another time is another plan.
        assertEquals(emptyList<Plans.Event>(), Plans.due(listOf(event(3, 17 * h, 1.0)), setOf(checkedAt.checkIn(18 * h)), emptySet(), 20 * h))
    }

    private val min = 60_000L

    @Test
    fun aCheckInOpensTenMinutesBeforeThePlanAndClosesWhenItEnds() {
        val dinner = event(1, 18 * h, 1.0)
        assertFalse(dinner.open(18 * h - 10 * min - 1))
        assertTrue(dinner.open(18 * h - 10 * min))
        assertTrue(dinner.open(19 * h - 1))
        assertFalse(dinner.open(19 * h))
    }

    @Test
    fun aPlanCountsFromTheCheckInUnlessItWasByTheStart() {
        val dinner = event(1, 18 * h, 1.0)
        assertEquals(18 * h, dinner.countsFrom(18 * h - 10 * min))
        // Still 18:00 on the clock.
        assertEquals(18 * h, dinner.countsFrom(18 * h + 59_000))
        assertEquals(18 * h + min, dinner.countsFrom(18 * h + min))
        assertEquals(18 * h + 25 * min, dinner.countsFrom(18 * h + 25 * min + 30_000))
    }

    @Test
    fun aStoredCheckInKeepsItsTimeAndTheEarliestCounts() {
        val dinner = event(7, 18 * h, 1.0)
        val copy = event(3, 18 * h, 1.0)
        assertEquals(null, dinner.checkedInAt(emptySet()))
        assertEquals(18 * h + 5 * min, dinner.checkedInAt(setOf(dinner.checkIn(18 * h + 9 * min), copy.checkIn(18 * h + 5 * min))))
        // Stored before check-ins kept their time.
        assertEquals(18 * h, dinner.checkedInAt(setOf(dinner.key)))
    }
}
