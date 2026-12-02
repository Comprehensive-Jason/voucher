package io.github.comprehensivejason.voucher

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GuardTest {
    private val words = Guard.Words(
        label = "Voucher",
        appInfo = setOf("Force stop", "Uninstall"),
        admin = setOf("Deactivate this device admin app", "This admin app is active and allows the app Voucher"),
        accessibility = "Voucher's app and site blocking. It sees",
    )
    private val settings = "com.android.settings"

    @Test fun voucherAppInfoIsGuarded() =
        assertTrue(Guard.isOwnPage(settings, listOf("App info", "Voucher", "Open", "Uninstall", "Force stop"), words))

    @Test fun anotherAppsAppInfoIsNot() =
        assertFalse(Guard.isOwnPage(settings, listOf("App info", "Instagram", "Open", "Uninstall", "Force stop"), words))

    @Test fun theAppsListIsNot() =
        assertFalse(Guard.isOwnPage(settings, listOf("Apps", "Anki", "Voucher", "YouTube", "Sort"), words))

    @Test fun voucherAccessibilityPageIsGuarded() =
        assertTrue(Guard.isOwnPage(settings, listOf("Voucher", "On", "Voucher's app and site blocking. It sees which app is in front"), words))

    @Test fun theAccessibilityListIsNot() =
        assertFalse(Guard.isOwnPage(settings, listOf("Installed apps", "Voucher", "On", "Brave", "Off"), words))

    @Test fun theSwitchOffPromptIsGuarded() =
        assertTrue(Guard.isOwnPage(settings, listOf("Stop Voucher?", "Cancel", "Stop"), words))

    @Test fun voucherDeviceAdminPageIsGuarded() =
        assertTrue(Guard.isOwnPage(settings, listOf("Device admin app", "Voucher", "Deactivate this device admin app"), words))

    @Test fun turningTheAdminOnIsNot() =
        assertFalse(Guard.isOwnPage(settings, listOf("Device admin app", "Voucher", "Activate this device admin app"), words))

    /** As the emulator shows it to the service: no Deactivate button, only the status line. */
    @Test fun theAdminPageIsKnownByItsStatusLine() =
        assertTrue(Guard.isOwnPage(settings, listOf("Device admin app", "Navigate up", "Voucher",
            "This admin app is active and allows the app Voucher to perform the following operations:"), words))

    /** The activation page, during Setup, says "will allow" instead, and stays open. */
    @Test fun theActivationPageIsNot() =
        assertFalse(Guard.isOwnPage(settings, listOf("Device admin app", "Voucher",
            "Activating this admin app will allow the app Voucher to perform the following operations:"), words))

    @Test fun uninstallingVoucherIsGuarded() =
        assertTrue(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Do you want to uninstall this app?"), words))

    @Test fun uninstallingAnotherAppIsNot() =
        assertFalse(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Instagram", "Do you want to uninstall this app?"), words))
}
