package io.github.comprehensivejason.voucher

import android.Manifest
import android.app.Activity
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONObject

@InvokeArg
class PartArgs { var part: String = "" }

@InvokeArg
class PackageArgs { var pkg: String = "" }

@InvokeArg
class IconArgs {
    var pkg: String = ""
    var size: Int = 152
}

@InvokeArg
class HomeArgs { var closed: Boolean = false }

@InvokeArg
class ShareArgs { var title: String = ""; var text: String = "" }

@InvokeArg
class CountArgs { var count: Int = 1 }

/**
 * What the interface asks of the phone itself. Reached from Rust's `device`
 * command; everything slow runs off the main thread.
 */
@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications")])
class VoucherPlugin(private val activity: Activity) : Plugin(activity) {
    private fun background(invoke: Invoke, work: () -> Any?) {
        Thread {
            try {
                when (val result = work()) {
                    is JSObject -> invoke.resolve(result)
                    is JSONObject -> invoke.resolve(JSObject(result.toString()))
                    null -> invoke.resolve(JSObject().put("value", JSONObject.NULL))
                    else -> invoke.resolve(JSObject().put("value", result))
                }
            } catch (e: Exception) {
                invoke.reject(e.toString())
            }
        }.start()
    }

    /** The app's own tear: true if the Ledger Redeemed, false if it said no,
     *  null with no answer. Through Enforcer.redeem, which keeps the id of a
     *  tear whose answer never came for every way of tearing. */
    @Command
    fun redeem(invoke: Invoke) {
        val count = invoke.parseArgs(CountArgs::class.java).count
        background(invoke) { Enforcer.redeem(activity, count) }
    }

    @Command
    fun protection(invoke: Invoke) {
        val blocking = Permissions.blocking(activity)
        val admin = Permissions.admin(activity)
        val usage = Permissions.usageAccess(activity)
        val battery = Permissions.battery(activity)
        // All four on, seen from inside Voucher: from now on its settings pages
        // are guarded. Not sooner, so granting them in Settings isn't cut short.
        if (blocking && admin && usage && battery) Store.setArmed(activity, true)
        invoke.resolve(JSObject()
            .put("blocking", blocking)
            .put("admin", admin)
            .put("usageAccess", usage)
            .put("battery", battery)
            .put("notifications", Permissions.notifications(activity))
            .put("live", LiveUpdates.block(activity)?.id))
    }

    @Command
    fun openSettings(invoke: Invoke) {
        val part = invoke.parseArgs(PartArgs::class.java).part
        val intent = when (part) {
            "usageAccess" -> Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS)
            // Straight to Voucher's own switch where Android allows it, else the Accessibility list.
            "blocking" -> Intent("android.settings.ACCESSIBILITY_DETAILS_SETTINGS")
                .putExtra(Intent.EXTRA_COMPONENT_NAME, ComponentName(activity, VoucherAccessibilityService::class.java).flattenToString())
            "admin" -> Intent(DevicePolicyManager.ACTION_ADD_DEVICE_ADMIN)
                .putExtra(DevicePolicyManager.EXTRA_DEVICE_ADMIN, Enforcer.admin(activity))
                .putExtra(DevicePolicyManager.EXTRA_ADD_EXPLANATION, "While this is on, Voucher can't be uninstalled. Releasing this device in Rules, Protection turns it off at the Morning boundary.")
            "battery" -> Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${activity.packageName}"))
            "appInfo" -> Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${activity.packageName}"))
            // Android's own prompt the first time, and again after one refusal;
            // after a second refusal Android stops showing it, so Voucher's
            // notification settings open instead. Answers once the prompt does.
            "notifications" ->
                if (activity.shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS) || Store.once(activity, "asked-notifications")) {
                    return requestPermissionForAlias("notifications", invoke, "notificationsAnswered")
                } else {
                    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
                }
            "live" -> LiveUpdates.settings(activity)
            "aboutPhone" -> Intent(Settings.ACTION_DEVICE_INFO_SETTINGS)
            // Voucher's own page in Health Connect where Android allows it, else Health Connect's home.
            "healthConnect" -> Intent("android.health.connect.action.MANAGE_HEALTH_PERMISSIONS")
                .putExtra(Intent.EXTRA_PACKAGE_NAME, activity.packageName)
            else -> Intent(Settings.ACTION_SETTINGS)
        }
        val opened = runCatching { activity.startActivity(intent) }.isSuccess
        if (!opened && part == "blocking") runCatching { activity.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }
        if (!opened && part == "healthConnect") runCatching { activity.startActivity(Intent(androidx.health.connect.client.HealthConnectClient.ACTION_HEALTH_CONNECT_SETTINGS)) }
        invoke.resolve()
    }

    /**
     * Android's notifications prompt was answered; the interface looks at
     * protection again. Allowed, a pass now posts what was held back (the
     * Bank notification, Moments, questions) instead of in up to 30 seconds.
     */
    @PermissionCallback
    private fun notificationsAnswered(invoke: Invoke) {
        if (Permissions.notifications(activity)) EnforcerService.start(activity)
        invoke.resolve()
    }

    /** Apps with a launcher icon, for adding Focused time sources and blocklist entries. */
    @Command
    fun apps(invoke: Invoke) = background(invoke) {
        val pm = activity.packageManager
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val list = JSArray()
        pm.queryIntentActivities(launcher, PackageManager.ResolveInfoFlags.of(0))
            .map { it.activityInfo.packageName to it.loadLabel(pm).toString() }
            .distinctBy { it.first }
            .filter { it.first != activity.packageName }
            .sortedBy { it.second.lowercase() }
            .forEach { (pkg, label) -> list.put(JSObject().put("package", pkg).put("label", label)) }
        JSObject().put("value", list)
    }

    @Command
    fun usage(invoke: Invoke) = background(invoke) { Enforcer.usage(activity) }

    /** An app's launcher icon as a PNG data URL, `size` pixels wide: 152 for the blocked screen, less for lists. */
    @Command
    fun appIcon(invoke: Invoke) = background(invoke) {
        val args = invoke.parseArgs(IconArgs::class.java)
        val size = args.size.coerceIn(1, 512)
        val drawable = activity.packageManager.getApplicationIcon(args.pkg)
        // A small icon is drawn double and halved, since drawing a big picture
        // straight to a small size skips pixels and leaves rough edges.
        val drawn = if (size < 152) size * 2 else size
        val full = android.graphics.Bitmap.createBitmap(drawn, drawn, android.graphics.Bitmap.Config.ARGB_8888)
        drawable.setBounds(0, 0, drawn, drawn)
        drawable.draw(android.graphics.Canvas(full))
        val bitmap = android.graphics.Bitmap.createScaledBitmap(full, size, size, true)
        val out = java.io.ByteArrayOutputStream()
        bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, out)
        "data:image/png;base64," + android.util.Base64.encodeToString(out.toByteArray(), android.util.Base64.NO_WRAP)
    }

    /** Asks for Health Connect access; resolves false if Health Connect isn't on this device. */
    @Command
    fun requestHealth(invoke: Invoke) {
        if (Health.granted(activity)) return invoke.resolve(JSObject().put("value", true))
        val intent = Health.requestIntent(activity) ?: return invoke.resolve(JSObject().put("value", false))
        activity.startActivity(intent)
        // The answer arrives later; the interface checks again when it is visible.
        invoke.resolve(JSObject().put("value", false))
    }

    @Command
    fun healthGranted(invoke: Invoke) = background(invoke) { Health.granted(activity) }

    /** This device's calendars, grouped in the app by account: {granted, calendars: [{account, name, color}]}. */
    @Command
    fun calendars(invoke: Invoke) = background(invoke) { Calendars.list(activity) }

    /** Asks for calendar access; the answer arrives later, so the interface looks again when it is visible. */
    @Command
    fun requestCalendar(invoke: Invoke) {
        if (!Calendars.granted(activity)) activity.requestPermissions(arrayOf(android.Manifest.permission.READ_CALENDAR), CALENDAR_REQUEST)
        invoke.resolve()
    }

    /** Whether Plans can check in here: precise location is granted. */
    @Command
    fun locationGranted(invoke: Invoke) = background(invoke) { Plans.locationGranted(activity) }

    /** Asks for precise location, used only for a Plans check-in; the interface looks again when it is visible. */
    @Command
    fun requestLocation(invoke: Invoke) {
        if (!Plans.locationGranted(activity)) {
            activity.requestPermissions(arrayOf(android.Manifest.permission.ACCESS_FINE_LOCATION, android.Manifest.permission.ACCESS_COARSE_LOCATION), LOCATION_REQUEST)
        }
        invoke.resolve()
    }

    private companion object { const val CALENDAR_REQUEST = 41; const val LOCATION_REQUEST = 42 }

    /** Hands text (an export) to Android's share sheet: Obsidian, Drive, a file manager, … */
    @Command
    fun share(invoke: Invoke) {
        val args = invoke.parseArgs(ShareArgs::class.java)
        val send = Intent(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, args.title)
            .putExtra(Intent.EXTRA_TITLE, args.title)
            .putExtra(Intent.EXTRA_TEXT, args.text)
        activity.startActivity(Intent.createChooser(send, args.title))
        invoke.resolve()
    }

    @Command
    fun deviceId(invoke: Invoke) = invoke.resolve(JSObject().put("value", Store.deviceId(activity)))

    @Command
    fun pendingRoute(invoke: Invoke) = invoke.resolve(JSObject().put("value", Store.takePendingRoute(activity) ?: JSONObject.NULL))

    /**
     * Applies the latest Ledger answer right away, then opens the app that
     * was blocked. Reporting waits for the Enforcer's next pass, so the app
     * opens without waiting behind it.
     */
    @Command
    fun openApp(invoke: Invoke) = background(invoke) {
        val pkg = invoke.parseArgs(PackageArgs::class.java).pkg
        val d = Enforcer.apply(activity).decision
        if (!d.unlocked) throw IllegalStateException("Still locked")
        activity.packageManager.getLaunchIntentForPackage(pkg)?.let {
            activity.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
        true
    }

    /** "Close Instagram" or "Good night": back to the home screen. */
    @Command
    fun goHome(invoke: Invoke) {
        if (invoke.parseArgs(HomeArgs::class.java).closed) {
            Store.countClosed(activity, Enforcer.tickless(activity, Store.lastStatus(activity)))
        }
        activity.startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        invoke.resolve()
    }

    /**
     * Applies the Ledger's answer now, after the interface changed something
     * (a tear on Today, say), so a blocked app opens at once instead of at
     * the Enforcer's next pass, up to 30 seconds later. Not through the
     * Enforcer's own thread, which may be partway through a pass's reporting.
     */
    @Command
    fun refresh(invoke: Invoke) = background(invoke) {
        Enforcer.apply(activity)
        true
    }
}
