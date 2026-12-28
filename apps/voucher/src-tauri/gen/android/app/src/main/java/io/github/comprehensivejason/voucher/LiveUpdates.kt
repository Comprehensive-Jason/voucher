package io.github.comprehensivejason.voucher

import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings

/**
 * What keeps a running Unlock's Live Update (see Surfaces) off the status bar
 * and the Now Bar, where the person can do something about it. Protection
 * shows a row for it only then.
 */
object LiveUpdates {
    /** Each block's name is what the interface goes by (Protection.live in types.ts). */
    enum class Block(val id: String) {
        /** Voucher's own Live Updates switch is off, as OPPO ships it. */
        APP("app"),
        /** One UI shows only apps on Samsung's list until a developer option is on. */
        DEVELOPER("developer"),
        /** The same, with Developer options still hidden. */
        BUILD_NUMBER("buildNumber"),
    }

    /**
     * One UI's "Live notifications for all apps", in Settings.Secure. Samsung
     * doesn't document it; apps can read it but not change it.
     */
    private const val ALL_APPS = "enable_notification_nowbar_test"

    /**
     * The newest Android (One UI 9) on which the option is known to be needed.
     * It has no value until it's first switched, so up to here a Samsung
     * without one has it off; after, Samsung may have dropped it.
     */
    private const val LAST_KNOWN_SDK = 37

    data class Input(
        val sdk: Int,
        val samsung: Boolean,
        val notifications: Boolean,
        /** ALL_APPS, or null when it has no value. */
        val allApps: Int?,
        val developerOptions: Boolean,
        /** Android's own answer. On One UI it can be yes while nothing shows, so it isn't asked there. */
        val canPromote: Boolean,
        /** Android has a page with Voucher's Live Updates switch. */
        val appPage: Boolean,
    )

    fun block(i: Input): Block? = when {
        // Before Android 16 there are no Live Updates, and without notifications their own row comes first.
        i.sdk < Build.VERSION_CODES.BAKLAVA || !i.notifications -> null
        i.samsung -> when {
            i.allApps == 1 || (i.allApps == null && i.sdk > LAST_KNOWN_SDK) -> null
            i.developerOptions -> Block.DEVELOPER
            else -> Block.BUILD_NUMBER
        }
        !i.canPromote && i.appPage -> Block.APP
        else -> null
    }

    fun block(ctx: Context): Block? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA) return null
        val cr = ctx.contentResolver
        return block(Input(
            sdk = Build.VERSION.SDK_INT,
            samsung = Build.MANUFACTURER.equals("samsung", ignoreCase = true),
            notifications = Permissions.notifications(ctx),
            allApps = runCatching { Settings.Secure.getInt(cr, ALL_APPS) }.getOrNull(),
            developerOptions = Settings.Global.getInt(cr, Settings.Global.DEVELOPMENT_SETTINGS_ENABLED, 0) == 1,
            canPromote = ctx.getSystemService(NotificationManager::class.java).canPostPromotedNotifications(),
            appPage = appPage(ctx).resolveActivity(ctx.packageManager) != null,
        ))
    }

    /** The screen that lifts what blocks it now. */
    fun settings(ctx: Context): Intent = when (block(ctx)) {
        Block.DEVELOPER -> Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)
        Block.BUILD_NUMBER -> Intent(Settings.ACTION_DEVICE_INFO_SETTINGS)
        Block.APP -> appPage(ctx)
        null -> Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName)
    }

    private fun appPage(ctx: Context) =
        Intent("android.settings.APP_NOTIFICATION_PROMOTION_SETTINGS").putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName)
}
