package io.github.comprehensivejason.voucher

import android.annotation.SuppressLint
import android.content.Context

/**
 * Recognises the settings pages that could switch Voucher off: its App info
 * (Force stop, Uninstall, Clear data), its Accessibility page, its device
 * admin page, and the prompt to uninstall it (not the one to update it).
 * Only those are guarded; the rest of Settings stays usable (ADR 0012,
 * option B). It goes by the words on screen, in English and in whatever
 * Settings itself calls its buttons.
 */
object Guard {
    /**
     * Where those pages live: Settings (Samsung's too), One UI's own
     * Accessibility settings, and the package installer.
     */
    val PACKAGES = setOf(
        "com.android.settings",
        "com.samsung.accessibility",
        "com.google.android.packageinstaller",
        "com.android.packageinstaller",
    )
    private val INSTALLERS = setOf("com.google.android.packageinstaller", "com.android.packageinstaller")

    /** The words that mark Voucher's pages, for one language. */
    data class Words(
        /** Voucher's name, as its icon shows it. */
        val label: String,
        /** Buttons only an app's own App info has. */
        val appInfo: Set<String>,
        /**
         * Words only Voucher's device admin page has. Its Deactivate button
         * isn't shown to Accessibility services (seen on the emulator), so the
         * status line above it, which names Voucher, counts too.
         */
        val admin: Set<String>,
        /** The start of the Accessibility service's description, shown on its page. */
        val accessibility: String,
        /** Words of the installer's uninstall prompt. */
        val uninstall: Set<String>,
        /**
         * Words of the installer's update prompt and of the installing and
         * result screens after it, which stay open so updates can install
         * and a failure can say why. An installer window naming Voucher is
         * guarded unless it reads as one of those and not as an uninstall, so
         * a language whose words aren't known here guards both. Each must
         * begin a line on screen, not just appear in one, since another
         * language's "uninstalling" can contain its "installing".
         */
        val update: Set<String> = ENGLISH_UPDATE,
    )

    /** The update flow's lines in English, for when the installer's own strings can't be read. */
    val ENGLISH_UPDATE = setOf("Update", "Do you want to update this app?", "Do you want to install this update",
        "Installing", "Updating", "App installed", "App updated", "App not installed")

    fun words(ctx: Context): Words {
        val label = ctx.applicationInfo.loadLabel(ctx.packageManager).toString()
        return Words(
            label = label,
            appInfo = setOfNotNull("Force stop", "Uninstall", "Clear data", "Clear storage",
                settingsString(ctx, "force_stop"), settingsString(ctx, "uninstall_text")),
            admin = setOfNotNull("Deactivate this device admin app", "allows the app $label to perform",
                settingsString(ctx, "remove_device_admin"), settingsUpTo(ctx, "device_admin_status", label)),
            accessibility = ctx.getString(R.string.accessibility_description).take(40),
            uninstall = setOfNotNull("uninstall", settingsString(ctx, "uninstall_text")) +
                installerStrings(ctx, "uninstall_application_text", "uninstall_application_text_all_users"),
            update = ENGLISH_UPDATE +
                installerStrings(ctx, "install_confirm_question_update",
                    "update_anyway", "installing", "install_done", "install_failed",
                    // A failed update shows its reason instead of install_failed.
                    "install_failed_blocked", "install_failed_conflict", "install_failed_incompatible", "install_failed_invalid_apk"),
        )
    }

    /**
     * Whether the window of [pkg] showing [texts] is one of Voucher's own
     * settings pages. Each test pairs Voucher's name with something only that
     * page has, so the Apps list or Accessibility list, which name Voucher
     * too, stay open.
     */
    fun isOwnPage(pkg: String, texts: List<String>, w: Words): Boolean {
        val named = texts.any { it.trim().equals(w.label, ignoreCase = true) }
        if (pkg in INSTALLERS) {
            val uninstall = texts.any { t -> w.uninstall.any { t.contains(it, ignoreCase = true) } }
            val update = texts.any { t -> w.update.any { t.trim().startsWith(it, ignoreCase = true) } }
            return texts.any { it.contains(w.label, ignoreCase = true) } && (uninstall || !update)
        }
        if (w.accessibility.isNotBlank() && texts.any { it.startsWith(w.accessibility) }) return true
        val switchOff = setOf("Use ${w.label}", "Stop ${w.label}?", "Turn off ${w.label}?")
        if (texts.any { t -> switchOff.any { t.trim().equals(it, ignoreCase = true) } }) return true
        if (!named) return false
        if (texts.any { t -> w.appInfo.any { t.trim().equals(it, ignoreCase = true) } }) return true
        return texts.any { t -> w.admin.any { t.contains(it, ignoreCase = true) } }
    }

    /**
     * One of Settings' own strings that names an app ("…allows the app %1$s
     * to…"), filled in with [label] and cut after it, so the words after it
     * needn't match. Null if Settings has no such string.
     */
    @SuppressLint("DiscouragedApi")
    private fun settingsUpTo(ctx: Context, name: String, label: String): String? = runCatching {
        val res = ctx.packageManager.getResourcesForApplication("com.android.settings")
        val id = res.getIdentifier(name, "string", "com.android.settings")
        val raw = if (id == 0) null else res.getString(id)
        val at = raw?.indexOf("%1\$s")?.takeIf { it >= 0 }
        if (raw == null || at == null) null else raw.substring(0, at) + label
    }.getOrNull()

    /**
     * The package installer's own strings, in the phone's language. One with
     * a placeholder is left out: cut short, it can become a phrase as
     * general as "this app", which begins other prompts too. Empty if
     * neither installer has them.
     */
    @SuppressLint("DiscouragedApi")
    private fun installerStrings(ctx: Context, vararg names: String): Set<String> = INSTALLERS.flatMap { pkg ->
        runCatching {
            val res = ctx.packageManager.getResourcesForApplication(pkg)
            names.mapNotNull { name ->
                val id = res.getIdentifier(name, "string", pkg)
                if (id == 0) null else res.getString(id).trim().takeIf { it.length >= 4 && !it.contains('%') }
            }
        }.getOrDefault(emptyList())
    }.toSet()

    /** One of Settings' own strings, in the phone's language, or null if it has none by that name. */
    @SuppressLint("DiscouragedApi")
    private fun settingsString(ctx: Context, name: String): String? = runCatching {
        val res = ctx.packageManager.getResourcesForApplication("com.android.settings")
        val id = res.getIdentifier(name, "string", "com.android.settings")
        if (id == 0) null else res.getString(id).takeIf { it.isNotBlank() && !it.contains('%') }
    }.getOrNull()
}
