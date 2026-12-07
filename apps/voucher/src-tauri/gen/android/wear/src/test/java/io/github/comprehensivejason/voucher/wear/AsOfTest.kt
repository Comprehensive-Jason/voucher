package io.github.comprehensivejason.voucher.wear

import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.ZoneId
import java.time.ZonedDateTime

class AsOfTest {
    private val zone = ZoneId.of("America/Los_Angeles")
    private fun at(month: Int, day: Int, hour: Int, minute: Int) =
        ZonedDateTime.of(2026, month, day, hour, minute, 0, 0, zone).toInstant().toEpochMilli()
    // Sunday 2026-12-06, 09:00.
    private val now = at(12, 6, 9, 0)

    @Test
    fun todayIsJustTheTime() {
        assertEquals("08:05", asOf(at(12, 6, 8, 5), now, zone))
    }

    @Test
    fun anotherDayThisPastWeekSaysWhichDay() {
        assertEquals("Sat 23:50", asOf(at(12, 5, 23, 50), now, zone))
        assertEquals("Mon 14:00", asOf(at(11, 30, 14, 0), now, zone))
    }

    @Test
    fun aWeekOrMoreAgoSaysTheDate() {
        assertEquals("Nov 29 14:00", asOf(at(11, 29, 14, 0), now, zone))
    }
}
