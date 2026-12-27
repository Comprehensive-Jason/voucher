package io.github.comprehensivejason.voucher

import io.github.comprehensivejason.voucher.TrustedClock.Mark
import org.junit.Assert.assertEquals
import org.junit.Test

class TrustedClockTest {
    private val hour = 3_600_000L

    @Test fun withNothingKnownItIsTheWallClock() =
        assertEquals(1_000L, TrustedClock.trusted(wall = 1_000L, elapsed = 50L, last = null, ledger = null))

    @Test fun settingTheClockBackDoesNotTurnTimeBack() {
        // Last answer 12:00 at boot time 10 s; a minute later the wall clock says 11:00.
        val last = Mark(at = 12 * hour, elapsed = 10_000L)
        assertEquals(12 * hour + 60_000L, TrustedClock.trusted(wall = 11 * hour, elapsed = 70_000L, last = last, ledger = null))
    }

    @Test fun aWallClockAheadIsTakenAsIs() {
        val last = Mark(at = 12 * hour, elapsed = 10_000L)
        assertEquals(13 * hour, TrustedClock.trusted(wall = 13 * hour, elapsed = 70_000L, last = last, ledger = null))
    }

    @Test fun afterARestartTheLastAnswerIsAFloor() {
        // The since-boot timer starts again below the mark's.
        val last = Mark(at = 12 * hour, elapsed = 900_000L)
        assertEquals(12 * hour, TrustedClock.trusted(wall = 9 * hour, elapsed = 5_000L, last = last, ledger = null))
    }

    @Test fun theLedgerDecidesEvenOverAClockSetAhead() {
        // Set ahead by a day and back: once the Ledger answers, its time wins.
        val last = Mark(at = 36 * hour, elapsed = 10_000L)
        val ledger = Mark(at = 12 * hour, elapsed = 20_000L)
        assertEquals(12 * hour + 30_000L, TrustedClock.trusted(wall = 12 * hour, elapsed = 50_000L, last = last, ledger = ledger))
    }

    @Test fun aLedgerTimeFromBeforeARestartIsIgnored() {
        val ledger = Mark(at = 12 * hour, elapsed = 900_000L)
        assertEquals(10 * hour, TrustedClock.trusted(wall = 10 * hour, elapsed = 5_000L, last = null, ledger = ledger))
    }
}
