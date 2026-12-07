package io.github.comprehensivejason.voucher

import android.app.AppOpsManager
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.os.PowerManager
import android.os.Process
import android.provider.Settings

/** Which protection parts are on, for Rules and Setup. */
object Permissions {
    fun usageAccess(ctx: Context): Boolean {
        val ops = ctx.getSystemService(AppOpsManager::class.java)
        val mode = ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), ctx.packageName)
        return mode == AppOpsManager.MODE_ALLOWED
    }

    /** The Accessibility service, which blocks apps and sites and guards Voucher's settings (ADR 0012). */
    fun blocking(ctx: Context): Boolean {
        val enabled = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
        val ours = ComponentName(ctx, VoucherAccessibilityService::class.java).flattenToString()
        return enabled.split(':').any { it.equals(ours, ignoreCase = true) }
    }

    /** Device admin, which stops Voucher being uninstalled while it is on. */
    fun admin(ctx: Context): Boolean = Enforcer.dpm(ctx).isAdminActive(Enforcer.admin(ctx))

    /** Battery optimization off, so Android doesn't stop Voucher in the background. */
    fun battery(ctx: Context): Boolean =
        ctx.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(ctx.packageName)

    /**
     * Notifications allowed, so the Bank's notification and its Unlock button
     * show, and Moments, questions, and Verdicts can arrive. Optional.
     */
    fun notifications(ctx: Context): Boolean =
        ctx.getSystemService(NotificationManager::class.java).areNotificationsEnabled()
}
