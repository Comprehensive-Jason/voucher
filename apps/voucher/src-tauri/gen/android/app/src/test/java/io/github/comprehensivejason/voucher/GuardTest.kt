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
        uninstall = setOf("uninstall"),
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

    /** In a language whose words aren't known (Polish, with only English and Settings' "Odinstaluj"), an uninstall prompt is still guarded. */
    @Test fun uninstallInAnUnknownLanguageIsGuarded() =
        assertTrue(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Odinstalować tę aplikację?", "Anuluj", "OK"), words.copy(uninstall = setOf("uninstall", "Odinstaluj"))))

    /** With the installer's own words for that language, it's still guarded, and its update prompt stays open. */
    @Test fun installerWordsKeepAnUpdateOpen() {
        val pl = words.copy(uninstall = setOf("uninstall", "Odinstalować tę aplikację?"), update = setOf("update", "Zaktualizować tę aplikację?"))
        assertTrue(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Odinstalować tę aplikację?", "Anuluj", "OK"), pl))
        assertFalse(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Zaktualizować tę aplikację?", "Anuluj", "Aktualizuj"), pl))
    }

    /** After Update, the installer's progress and result screens name Voucher too, and stay open. */
    @Test fun installingAndItsResultAreNot() {
        val en = words.copy(update = Guard.ENGLISH_UPDATE + "The package was blocked from being installed.")
        for (text in listOf("Installing\u2026", "App installed.", "App not installed.", "The package was blocked from being installed."))
            assertFalse(text, Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", text), en))
    }

    /** An update from a different source: its message is rich text, so its "Update anyway" button is what reads as an update. */
    @Test fun ownerChangeUpdateInPolishIsNot() {
        val pl = words.copy(uninstall = setOf("uninstall", "Odinstalować tę aplikację?"), update = setOf("update", "Zaktualizuj mimo to"))
        assertFalse(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Zaktualizować tę aplikację z: Obtainium?", "Anuluj", "Zaktualizuj mimo to"), pl))
    }

    /** Basque's "uninstalling" contains its "installing": the uninstall's progress screen is still guarded. */
    @Test fun uninstallingProgressInBasqueIsGuarded() {
        val eu = words.copy(uninstall = setOf("uninstall", "Desinstalatu"), update = Guard.ENGLISH_UPDATE + "Instalatzen\u2026")
        assertTrue(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher desinstalatzen\u2026"), eu))
        assertFalse(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Instalatzen\u2026"), eu))
    }

    /** Obtainium's update prompt names Voucher too, and stays open so updates can install. */
    @Test fun updatingVoucherIsNot() =
        assertFalse(Guard.isOwnPage("com.google.android.packageinstaller", listOf("Voucher", "Do you want to update this app?", "Cancel", "Update"), words))

    @Test fun updatingVoucherOnAospIsNot() =
        assertFalse(Guard.isOwnPage("com.android.packageinstaller", listOf("Voucher", "Do you want to install this update to this existing app?", "Cancel", "Install"), words))

    /** Whether the service checks [pkg]'s window at all, and finds Voucher's page in it. */
    private fun guarded(pkg: String, texts: List<String>) = pkg in Guard.PACKAGES && Guard.isOwnPage(pkg, texts, words)

    /** One UI keeps Accessibility in its own package; Voucher's page there shows the description under its switch. */
    @Test fun oneUiAccessibilityPageIsGuarded() =
        assertTrue(guarded("com.samsung.accessibility", listOf("Voucher", "On", "Voucher's app and site blocking. It sees which app is in front", "Settings")))

    @Test fun oneUiSwitchOffPromptIsGuarded() =
        assertTrue(guarded("com.samsung.accessibility", listOf("Turn off Voucher?", "Cancel", "Turn off")))

    @Test fun oneUiInstalledAppsListIsNot() =
        assertFalse(guarded("com.samsung.accessibility", listOf("Installed apps", "Voucher", "On", "Brave", "Off")))
}
