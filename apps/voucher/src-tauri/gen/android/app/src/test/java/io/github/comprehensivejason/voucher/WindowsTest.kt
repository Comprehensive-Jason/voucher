package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WindowsTest {
    private val voucher = "io.github.comprehensivejason.voucher"
    private val launcher = "com.google.android.apps.nexuslauncher"
    private val clock = "com.google.android.deskclock"
    private val youtube = "com.google.android.youtube"
    private val settings = "com.android.settings"

    private fun app(pkg: String?, active: Boolean = false) =
        Windows.Entry(pkg = pkg, isApplication = true, isActive = active)

    private fun system(pkg: String?) =
        Windows.Entry(pkg = pkg, isApplication = false)

    @Test
    fun singleBlockedAppIsFound() {
        val windows = listOf(system("com.android.systemui"), app(clock, active = true))
        assertEquals(clock, Windows.blockedPackage(windows, setOf(clock), voucher, launcher, clock))
    }

    @Test
    fun singleUnblockedAppIsIgnored() {
        val windows = listOf(app(settings, active = true))
        assertNull(Windows.blockedPackage(windows, setOf(clock), voucher, launcher, settings))
    }

    @Test
    fun emptyBlockedSetReturnsNull() {
        val windows = listOf(app(clock, active = true))
        assertNull(Windows.blockedPackage(windows, emptySet(), voucher, launcher, clock))
    }

    @Test
    fun unfocusedBlockedAppInSplitScreenIsFound() {
        val windows = listOf(
            app(settings, active = true),
            system("com.android.systemui"),
            app(clock, active = false),
        )
        assertEquals(clock, Windows.blockedPackage(windows, setOf(clock), voucher, launcher, settings))
    }

    @Test
    fun focusedBlockedAppInSplitScreenWinsOverSecondBlockedApp() {
        val windows = listOf(
            app(clock, active = false),
            app(youtube, active = true),
        )
        assertEquals(youtube, Windows.blockedPackage(windows, setOf(clock, youtube), voucher, launcher, youtube))
    }

    @Test
    fun blockedPopupOverFocusedAppOrLauncherIsFound() {
        val overSettings = listOf(app(clock, active = false), app(settings, active = true))
        assertEquals(clock, Windows.blockedPackage(overSettings, setOf(clock), voucher, launcher, settings))
        val overLauncher = listOf(app(clock, active = false), app(launcher, active = true))
        assertEquals(clock, Windows.blockedPackage(overLauncher, setOf(clock), voucher, launcher, launcher))
    }

    @Test
    fun voucherAndLauncherNeverCountEvenIfInBlockedSet() {
        val windows = listOf(
            app(voucher, active = true),
            app(launcher, active = false),
        )
        assertNull(Windows.blockedPackage(windows, setOf(voucher, launcher), voucher, launcher, voucher))
        assertFalse(Windows.isBlockedApp(voucher, setOf(voucher, launcher), voucher, launcher))
        assertFalse(Windows.isBlockedApp(launcher, setOf(voucher, launcher), voucher, launcher))
    }

    @Test
    fun voucherWithUnblockedAppInSplitScreenIsIgnored() {
        val windows = listOf(
            app(voucher, active = true),
            app(settings, active = false),
        )
        assertNull(Windows.blockedPackage(windows, setOf(clock), voucher, launcher, voucher))
    }

    @Test
    fun voucherInOneHalfDoesNotHideBlockedAppInOtherHalf() {
        val windows = listOf(
            app(voucher, active = true),
            app(clock, active = false),
        )
        assertEquals(clock, Windows.blockedPackage(windows, setOf(clock), voucher, launcher, voucher))
        assertFalse(Windows.alreadyCovered(windows, voucher, voucher, clock))
    }

    @Test
    fun nonApplicationWindowsAndNullPackagesAreIgnored() {
        val windows = listOf(
            system(clock),
            app(null, active = false),
            app(settings, active = true),
        )
        assertNull(Windows.blockedPackage(windows, setOf(clock), voucher, launcher, settings))
        val withBlocked = windows + app(clock, active = false)
        assertEquals(clock, Windows.blockedPackage(withBlocked, setOf(clock), voucher, launcher, settings))
    }

    @Test
    fun emptyWindowListFallsBackToActivePackage() {
        assertEquals(clock, Windows.blockedPackage(emptyList(), setOf(clock), voucher, launcher, clock))
        assertNull(Windows.blockedPackage(emptyList(), setOf(voucher, launcher), voucher, launcher, voucher))
        assertNull(Windows.blockedPackage(emptyList(), setOf(voucher, launcher), voucher, launcher, launcher))
    }

    @Test
    fun alreadyCoveredOnlyWhenBlockedAppIsGoneAndVoucherIsActive() {
        assertTrue(Windows.alreadyCovered(listOf(app(voucher, active = true)), voucher, voucher, clock))
        assertFalse(Windows.alreadyCovered(listOf(app(voucher, active = true), app(clock, active = false)), voucher, voucher, clock))
        assertFalse(Windows.alreadyCovered(listOf(app(clock, active = true)), clock, voucher, clock))
        assertTrue(Windows.alreadyCovered(emptyList(), voucher, voucher, clock))
        assertFalse(Windows.alreadyCovered(emptyList(), clock, voucher, clock))
    }
}
