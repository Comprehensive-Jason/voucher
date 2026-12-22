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

    @Test
    fun onlyOtherDisplaysGetOverlaysAndEachCountsItsOwnOpeningOnce() {
        val screens = mapOf(0 to listOf(app(youtube)), 2 to listOf(app(clock)), 7 to listOf(app(clock)))
        val first = Windows.overlays(emptyMap(), screens, blocked, voucher, launcher)
        assertEquals(mapOf(2 to Windows.Overlay(clock, true), 7 to Windows.Overlay(clock, true)), first)
        val again = Windows.overlays(first, screens, blocked, voucher, launcher)
        assertEquals(mapOf(2 to Windows.Overlay(clock, false), 7 to Windows.Overlay(clock, false)), again)
    }

    @Test
    fun displaysIgnoreBothLaunchersSystemUiAndVoucher() {
        val desktop = "com.example.desktop"
        val ignored = listOf(voucher, launcher, desktop, "com.android.systemui")
        val windows = ignored.map { app(it) } + system(clock) + app(null)
        val overlays = Windows.overlays(emptyMap(), mapOf(5 to windows), blocked + ignored, voucher, launcher, desktop)
        assertTrue(overlays.isEmpty())
    }

    @Test
    fun aChangeOfFocusKeepsTheCoverButChangingAppsCountsAgain() {
        val first = Windows.overlays(emptyMap(), mapOf(1 to listOf(app(clock))), blocked, voucher, launcher)
        val split = mapOf(1 to listOf(app(youtube, active = true), app(clock)))
        val same = Windows.overlays(first, split, blocked, voucher, launcher)
        assertEquals(Windows.Overlay(clock, false), same[1])
        val changed = Windows.overlays(same, split, blocked - clock, voucher, launcher)
        assertEquals(Windows.Overlay(youtube, true), changed[1])
        assertTrue(Windows.overlays(changed, split, emptySet(), voucher, launcher).isEmpty())
    }

    @Test
    fun closingAnAppOrDisconnectingItsDisplayEndsTheOpening() {
        val screens = mapOf(2 to listOf(app(clock)), 7 to listOf(pip(youtube)))
        val first = Windows.overlays(emptyMap(), screens, blocked, voucher, launcher)
        val gone = Windows.overlays(first, mapOf(2 to listOf(app(settings))), blocked, voucher, launcher)
        assertTrue(gone.isEmpty())
        val again = Windows.overlays(gone, screens, blocked, voucher, launcher)
        assertEquals(mapOf(2 to Windows.Overlay(clock, true), 7 to Windows.Overlay(youtube, true)), again)
    }

    // Sequences through decide: one look at the windows after another.

    private val instagram = "com.instagram.android"
    private val blocked = setOf(clock, youtube, instagram)

    private fun pip(pkg: String) = Windows.Entry(pkg = pkg, isApplication = true, isPip = true)

    /** Runs looks at [steps] (time, windows, Voucher split), returning every action taken and the memory after. */
    private fun run(
        steps: List<Triple<Long, List<Windows.Entry>, Boolean>>,
        start: Windows.Memory = Windows.Memory(),
        hint: String? = null,
    ): Pair<List<Windows.Action>, Windows.Memory> {
        var memory = start
        val actions = mutableListOf<Windows.Action>()
        for ((now, windows, split) in steps) {
            val active = windows.firstOrNull { it.isActive }?.pkg
            val (action, next) = Windows.decide(memory, now, windows, blocked, voucher, launcher, active, split, hint)
            memory = next
            if (action != null) actions += action
        }
        return actions to memory
    }

    @Test
    fun manyEventsForOneOpeningCoverOnceAndCountOnce() {
        val showing = listOf(app(clock, active = true))
        val (actions, _) = run((0L until 10L).map { Triple(it * 50, showing, false) })
        assertEquals(listOf(Windows.Action(clock, Windows.Way.COVER, count = true)), actions)
    }

    @Test
    fun theClosingWindowStillListedUnderVoucherIsNotCoveredAgain() {
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(clock, active = true)), false),
                // Voucher opens over it; the clock's window lingers for the animation.
                Triple(100L, listOf(app(clock), app(voucher, active = true)), false),
                Triple(400L, listOf(app(clock), app(voucher, active = true)), false),
                Triple(3_000L, listOf(app(clock), app(voucher, active = true)), false),
            ),
        )
        assertEquals(1, actions.size)
    }

    @Test
    fun comingBackFromTheBlockedScreenIsCoveredAgainButNotCounted() {
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(clock, active = true)), false),
                Triple(200L, listOf(app(voucher, active = true)), false),
                Triple(900L, listOf(app(clock, active = true)), false),
            ),
        )
        assertEquals(listOf(true, false), actions.map { it.count })
        assertTrue(actions.all { it.way == Windows.Way.COVER })
    }

    @Test
    fun aLaterOpeningCountsAgain() {
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(clock, active = true)), false),
                Triple(200L, listOf(app(voucher, active = true)), false),
                Triple(10_000L, listOf(app(clock, active = true)), false),
            ),
        )
        assertEquals(listOf(true, true), actions.map { it.count })
    }

    @Test
    fun aCoverThatNeverShowsIsAskedForAgainAfterItSettles() {
        val showing = listOf(app(clock, active = true))
        val (actions, _) = run(listOf(Triple(0L, showing, false), Triple(1_000L, showing, false), Triple(2_500L, showing, false)))
        assertEquals(2, actions.size)
    }

    @Test
    fun pictureInPictureIsExpandedOncePerSession() {
        val floating = listOf(app(voucher, active = true), pip(youtube))
        val (actions, memory) = run((0L until 20L).map { Triple(it * 300, floating, false) })
        assertEquals(listOf(Windows.Action(youtube, Windows.Way.EXPAND, count = true)), actions)
        assertEquals(setOf(youtube), memory.expanded)
    }

    @Test
    fun anExpandedAppIsCoveredWhenItFillsTheScreen() {
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(launcher, active = true), pip(youtube)), false),
                Triple(300L, listOf(app(youtube, active = true)), false),
            ),
        )
        assertEquals(listOf(Windows.Way.EXPAND, Windows.Way.COVER), actions.map { it.way })
        assertEquals(listOf(true, false), actions.map { it.count })
    }

    @Test
    fun aNewPictureInPictureSessionIsExpandedAgain() {
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(launcher, active = true), pip(youtube)), false),
                Triple(300L, listOf(app(launcher, active = true)), false),
                Triple(20_000L, listOf(app(launcher, active = true), pip(youtube)), false),
            ),
        )
        assertEquals(listOf(Windows.Way.EXPAND, Windows.Way.EXPAND), actions.map { it.way })
    }

    @Test
    fun hopsStopAfterTwoWhenTheSplitNeverEnds() {
        // Voucher stays in its half (DeX, desktop windows): the hop never wins the whole screen.
        val split = listOf(app(clock), app(voucher, active = true))
        val (actions, _) = run((0L until 30L).map { Triple(it * 700, split, true) })
        assertEquals(listOf(Windows.Way.HOP, Windows.Way.HOP), actions.map { it.way })
        assertEquals(1, actions.count { it.count })
    }

    @Test
    fun hopsStartOverOnceNoBlockedAppShows() {
        val split = listOf(app(clock), app(voucher, active = true))
        val (actions, _) = run(
            (0L until 6L).map { Triple(it * 700, split, true) } +
                Triple(10_000L, listOf(app(voucher, active = true)), false) +
                Triple(20_000L, split, true),
        )
        assertEquals(3, actions.size)
    }

    @Test
    fun theAppBeingCoveredStaysChosenWhileItShows() {
        // Two blocked apps side by side; the one being covered stays the one named.
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(instagram), app(clock, active = true)), false),
                Triple(2_500L, listOf(app(instagram, active = true), app(clock)), false),
            ),
        )
        assertEquals(listOf(clock, clock), actions.map { it.pkg })
        assertEquals(listOf(true, false), actions.map { it.count })
    }

    @Test
    fun twoBlockedAppsNeitherActivePicksTheFirstListed() {
        val windows = listOf(app(instagram), app(clock), app(settings, active = true))
        assertEquals(instagram, Windows.blockedPackage(windows, blocked, voucher, launcher, settings))
    }

    @Test
    fun anAppThatJustOpenedButIsNotListedYetIsCovered() {
        val (actions, _) = run(listOf(Triple(0L, listOf(app(launcher, active = true)), false)), hint = clock)
        assertEquals(listOf(Windows.Action(clock, Windows.Way.COVER, count = true)), actions)
    }

    @Test
    fun voucherActiveWithAnotherActivePackageReportedIsStillCovered() {
        // alreadyCovered's second branch: the active package reported is not Voucher's, but Voucher's window is active.
        val windows = listOf(app(voucher, active = true), app(settings))
        assertTrue(Windows.alreadyCovered(windows, settings, voucher, clock))
    }

    @Test
    fun aHopWaitsWhileVoucherIsActiveInItsHalf() {
        // Voucher has focus in its half: the hop is still on its way, so no second hop before it settles.
        val split = listOf(app(clock), app(voucher, active = true))
        val (actions, _) = run(listOf(Triple(0L, split, true), Triple(120L, split, true), Triple(700L, split, true)))
        assertEquals(1, actions.size)
    }

    @Test
    fun theHopsFullscreenStepNeitherEndsTheWaitNorStartsHopsOver() {
        // Each hop: the split, then the hop's own fullscreen screen hiding the clock, then back in the split.
        val split = listOf(app(clock), app(voucher, active = true))
        val hopping = listOf(app(voucher, active = true))
        val hop = { t: Long -> listOf(Triple(t, split, true), Triple(t + 300, hopping, true), Triple(t + 1_700, split, true)) }
        // Two hops' worth, then the split, which no further hop is asked for.
        val steps = hop(0L) + hop(2_500L) + (2L until 20L).map { Triple(it * 2_500, split, true) }
        val (actions, _) = run(steps)
        assertEquals(listOf(Windows.Way.HOP, Windows.Way.HOP), actions.map { it.way })
    }

    @Test
    fun anAppStillInPictureInPictureAfterExpandingDoesNotShieldAnother() {
        val (actions, _) = run(
            listOf(
                Triple(0L, listOf(app(launcher, active = true), pip(youtube)), false),
                // YouTube never left picture-in-picture; Instagram opens.
                Triple(1_000L, listOf(app(instagram, active = true), pip(youtube)), false),
            ),
        )
        assertEquals(listOf(youtube to Windows.Way.EXPAND, instagram to Windows.Way.COVER), actions.map { it.pkg to it.way })
    }

    @Test
    fun anAppOpeningBesideVoucherInSplitScreenIsCoveredBeforeItIsListed() {
        val (actions, _) = run(listOf(Triple(0L, listOf(app(voucher, active = true), app(settings)), true)), hint = clock)
        assertEquals(listOf(Windows.Action(clock, Windows.Way.HOP, count = true)), actions)
    }

    @Test
    fun anActiveWindowWhosePackageCouldNotBeReadFallsBackToTheActivePackage() {
        val windows = listOf(app(settings), app(null, active = true))
        assertEquals(clock, Windows.blockedPackage(windows, blocked, voucher, launcher, clock))
        // A listed active window without a blocked app keeps the fallback out.
        assertEquals(null, Windows.blockedPackage(listOf(app(settings, active = true)), blocked, voucher, launcher, clock))
    }

    @Test
    fun aPermissionDialogsTitleNamesTheAppThatAsked() {
        val labels = mapOf(clock to "Clock", youtube to "YouTube", instagram to "Instagram")
        assertEquals(youtube, Windows.askingApp("Allow YouTube to take pictures and record video?", labels, setOf(youtube)))
    }

    @Test
    fun anAllowedAppIsntCoveredWhenItsQuestionNamesABlockedOne() {
        val contacts = "com.android.contacts"
        val maps = "com.google.android.apps.maps"
        val labels = mapOf(contacts to "Contacts", maps to "Maps")
        assertEquals(null, Windows.askingApp("Allow Maps to access your contacts?", labels, setOf(contacts)))
        assertEquals(contacts, Windows.askingApp("Allow Contacts to access your contacts?", labels, setOf(contacts)))
    }

    @Test
    fun aLongerNameStartingThereIsTheAppThatAsked() {
        val music = "com.google.android.apps.youtube.music"
        val labels = mapOf(youtube to "YouTube", music to "YouTube Music")
        assertEquals(null, Windows.askingApp("Allow YouTube Music to send you notifications?", labels, setOf(youtube)))
        assertEquals(music, Windows.askingApp("Allow YouTube Music to send you notifications?", labels, setOf(music)))
    }

    @Test
    fun aNameInsideAnotherWordIsNotTheAppThatAsked() {
        assertEquals(null, Windows.askingApp("Allow Clockwork to send you notifications?", mapOf(clock to "Clock"), setOf(clock)))
        assertEquals(null, Windows.askingApp("Allow Maps to access this device's location?", mapOf(clock to "Clock", youtube to ""), setOf(clock, youtube)))
    }

    @Test
    fun twoAppsWithTheAskingNameAreCoveredOnlyIfBothAreBlocked() {
        val labels = mapOf(clock to "Clock", settings to "Clock")
        assertEquals(null, Windows.askingApp("Allow Clock to send you notifications?", labels, setOf(clock)))
        assertEquals(settings, Windows.askingApp("Allow Clock to send you notifications?", labels, setOf(clock, settings)))
    }

}
