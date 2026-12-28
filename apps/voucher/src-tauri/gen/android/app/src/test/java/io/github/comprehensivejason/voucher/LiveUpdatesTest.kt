package io.github.comprehensivejason.voucher

import io.github.comprehensivejason.voucher.LiveUpdates.Block
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LiveUpdatesTest {
    private val galaxy = LiveUpdates.Input(sdk = 36, samsung = true, notifications = true, allApps = 0,
        developerOptions = true, canPromote = true, appPage = true)
    private val other = galaxy.copy(samsung = false, allApps = null, developerOptions = false)

    @Test fun samsungNeedsItsDeveloperOptionEvenWhenAndroidSaysYes() =
        assertEquals(Block.DEVELOPER, LiveUpdates.block(galaxy))

    @Test fun hiddenDeveloperOptionsComeFirst() =
        assertEquals(Block.BUILD_NUMBER, LiveUpdates.block(galaxy.copy(developerOptions = false)))

    @Test fun anOptionNeverTouchedIsOff() =
        assertEquals(Block.DEVELOPER, LiveUpdates.block(galaxy.copy(sdk = 37, allApps = null)))

    @Test fun anOptionMissingFromANewerOneUiAsksForNothing() =
        assertNull(LiveUpdates.block(galaxy.copy(sdk = 38, allApps = null)))

    @Test fun nothingOnceTheOptionIsOnWhateverAndroidSays() {
        assertNull(LiveUpdates.block(galaxy.copy(allApps = 1)))
        // One UI 8.0's Android says no to every app, and its option works all the same.
        assertNull(LiveUpdates.block(galaxy.copy(allApps = 1, canPromote = false)))
    }

    @Test fun elsewhereTheAppsOwnSwitchDecides() {
        assertEquals(Block.APP, LiveUpdates.block(other.copy(canPromote = false)))
        assertNull(LiveUpdates.block(other))
    }

    @Test fun nothingWithoutAPageToSwitchItOn() =
        assertNull(LiveUpdates.block(other.copy(canPromote = false, appPage = false)))

    @Test fun nothingBeforeAndroid16OrWithNotificationsOff() {
        assertNull(LiveUpdates.block(galaxy.copy(sdk = 35)))
        assertNull(LiveUpdates.block(galaxy.copy(notifications = false)))
    }
}
