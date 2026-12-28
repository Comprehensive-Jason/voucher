package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.ZoneId
import java.time.ZonedDateTime

class StatusCardTest {
    private val zone = ZoneId.of("America/Los_Angeles")
    private val now = ZonedDateTime.of(2026, 12, 7, 20, 28, 0, 0, zone).toInstant()
    private val base = StatusCard.Input(
        connected = true, released = false, curfew = false, curfewEnd = "06:00:00",
        bank = 3, bankLimit = 5, earned = 10, goal = 16, unlockMinutes = 10, tearMinutes = 10, sickLeft = null, tried = 7,
        unlockEndsAt = null, unlockStartedAt = null, zone = zone, nowMillis = now.toEpochMilli(),
    )
    private fun unlocked(leftSeconds: Long, startedSecondsAgo: Long?) = base.copy(
        unlockEndsAt = now.epochSecond + leftSeconds,
        unlockStartedAt = startedSecondsAgo?.let { now.epochSecond - it },
    )

    @Test fun unlockedSaysUnlockedOnce() {
        val c = StatusCard.of(unlocked(12 * 60 + 11, 60))
        assertEquals("Unlocked", c.title)
        assertNull(c.subText)
    }

    @Test fun unlockedBodyGivesTheEndAndTheBank() =
        assertEquals("Locks 20:40 · 3 vouchers banked", StatusCard.of(unlocked(12 * 60, 60)).text)

    @Test fun unlockedWithAnEmptyBankSaysSo() =
        assertEquals("Locks 20:40 · Bank empty", StatusCard.of(unlocked(12 * 60, 60).copy(bank = 0)).text)

    @Test fun unlockedBarIsTheTimeLeftOfTheWholeRun() {
        // Two stacked Vouchers: 20 minutes, 5 gone.
        assertEquals(1200 to 900, StatusCard.of(unlocked(15 * 60, 5 * 60)).progress)
    }

    @Test fun unlockedBarWithoutAStartDrainsOverOneVoucher() =
        assertEquals(600 to 300, StatusCard.of(unlocked(5 * 60, null)).progress)

    @Test fun unlockedBarWithoutAStartNeverOverflows() =
        assertEquals(900 to 900, StatusCard.of(unlocked(15 * 60, null)).progress)

    @Test fun aRunLongerThanADayStillDrains() =
        // A fall-back Day is 25 hours, so a stacked run can pass 24.
        assertEquals(90_000 to 60, StatusCard.of(unlocked(60, 89_940)).progress)

    @Test fun anUnrecordedStartIsIgnored() =
        // The Ledger sends 1970 for an Unlock stored before it recorded starts.
        assertEquals(600 to 300, StatusCard.of(unlocked(5 * 60, null).copy(unlockStartedAt = 0)).progress)

    @Test fun unlockedCountsDown() {
        val c = StatusCard.of(unlocked(60, 540))
        assertEquals((now.epochSecond + 60) * 1000, c.countdownTo)
    }

    @Test fun tearingDuringAnUnlockAddsTime() =
        assertEquals("Add 10 min", StatusCard.of(unlocked(60, 540)).tear)

    @Test fun anEmptyBankHasNoTear() =
        assertNull(StatusCard.of(unlocked(60, 540).copy(bank = 0)).tear)

    @Test fun lockedLabelsTheGoalBarAndHasNoCountdown() {
        val c = StatusCard.of(base)
        assertEquals("3 vouchers banked", c.title)
        assertEquals("10 of 16 today", c.subText)
        assertEquals(16 to 10, c.progress)
        assertEquals("Paused apps tried 7 times", c.text)
        assertNull(c.countdownTo)
        assertEquals("Unlock 10 min", c.tear)
    }

    @Test fun lockedWithoutAGoalHasNoBar() {
        val c = StatusCard.of(base.copy(goal = 0, tried = 0))
        assertNull(c.subText)
        assertNull(c.progress)
        assertNull(c.text)
    }

    @Test fun bankFullSaysBankOnce() =
        assertEquals("Bank full: 5 vouchers", StatusCard.of(base.copy(bank = 5)).title)

    @Test fun curfewSaysCurfewOnce() {
        val c = StatusCard.of(base.copy(curfew = true))
        assertEquals("Curfew until 06:00", c.title)
        assertEquals("3 vouchers kept for the morning", c.text)
        assertNull(c.subText)
        assertNull(c.progress)
        assertNull(c.tear)
    }

    @Test fun curfewWithAnEmptyBank() =
        assertEquals("Sleep well", StatusCard.of(base.copy(curfew = true, bank = 0)).text)

    @Test fun releasedSaysReleasedOnce() {
        val c = StatusCard.of(base.copy(released = true))
        assertEquals("Not blocking on this device", c.title)
        assertEquals("Released in Rules", c.text)
        assertNull(c.subText)
        assertNull(c.tear)
    }

    @Test fun connectingHasOneLine() {
        val c = StatusCard.of(base.copy(connected = false))
        assertEquals("Connecting to your Ledger", c.title)
        assertNull(c.text)
    }

    @Test fun aRunningUnlockRedrawsEveryTwoSecondsForTenMinutes() =
        assertEquals(2_000L, StatusCard.stepMillis(StatusCard.of(unlocked(300, 300))))

    @Test fun redrawsStayBetweenOneAndTenSeconds() {
        assertEquals(1_000L, StatusCard.stepMillis(StatusCard.of(unlocked(30, 30))))
        assertEquals(10_000L, StatusCard.stepMillis(StatusCard.of(unlocked(3600 * 3, 3600 * 3))))
    }

    @Test fun lockedNeverRedraws() =
        assertNull(StatusCard.stepMillis(StatusCard.of(base)))

    @Test fun closeToCurfewTheButtonGivesWhatFits() {
        assertEquals("Unlock 8 min", StatusCard.of(base.copy(tearMinutes = 8)).tear)
        assertEquals("Add 5 min", StatusCard.of(unlocked(12 * 60, 60).copy(tearMinutes = 5)).tear)
    }

    @Test fun nothingFitsSoNothingIsOffered() {
        assertNull(StatusCard.of(base.copy(tearMinutes = 0)).tear)
        assertNull(StatusCard.of(unlocked(12 * 60, 60).copy(tearMinutes = 0)).tear)
    }

    @Test fun aSickDaySaysWhatItCanStillTearInsteadOfTheGoal() {
        val c = StatusCard.of(base.copy(sickLeft = 4))
        assertEquals("Sick Day · 4 left", c.subText)
        assertNull(c.progress)
        assertEquals("Unlock 10 min", c.tear)
    }
}
