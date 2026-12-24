package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.Instant

class HealthTest {
    private fun t(s: String) = Instant.parse(s)
    private fun minute(s: String) = t(s).epochSecond / 60

    @Test
    fun aBriskWalkUnderTheWorkoutHeartRateCountsNothing() {
        val walk = (0L until 30L).associate { minute("2026-12-23T23:30:00Z") + it to 128.0 }
        assertEquals(0, Health.zoneMinutes(walk, 150, emptyList()))
    }

    @Test
    fun eachMinuteAtTheWorkoutHeartRateCountsOnceHoweverHard() {
        val run = mapOf(1L to 149.9, 2L to 150.0, 3L to 175.0)
        assertEquals(2, Health.zoneMinutes(run, 150, emptyList()))
    }

    @Test
    fun aLoggedLiftCountsAllItsMinutesAndARunInsideItOnlyOnce() {
        val from = t("2026-12-23T14:00:00Z")
        val until = t("2026-12-24T14:00:00Z")
        val lift = Health.minutesOf(t("2026-12-23T18:00:00Z"), t("2026-12-23T18:45:00Z"), from, until)
        assertEquals(45, lift.count())
        // Five hard minutes during the lift, three more after it.
        val beats = (0L until 5L).associate { minute("2026-12-23T18:10:00Z") + it to 160.0 } +
            (0L until 3L).associate { minute("2026-12-23T18:45:00Z") + it to 160.0 }
        assertEquals(48, Health.zoneMinutes(beats, 150, listOf(lift)))
    }

    @Test
    fun aSessionCountsOnlyTheMinutesInsideTheDay() {
        val from = t("2026-12-23T14:00:00Z")
        val until = t("2026-12-24T14:00:00Z")
        assertEquals(10, Health.minutesOf(t("2026-12-23T13:50:00Z"), t("2026-12-23T14:10:00Z"), from, until).count())
        assertEquals(0, Health.minutesOf(t("2026-12-23T13:00:00Z"), t("2026-12-23T13:30:00Z"), from, until).count())
        // A session ending part-way through a minute still touches it.
        assertEquals(2, Health.minutesOf(t("2026-12-23T15:00:00Z"), t("2026-12-23T15:01:30Z"), from, until).count())
    }
}
