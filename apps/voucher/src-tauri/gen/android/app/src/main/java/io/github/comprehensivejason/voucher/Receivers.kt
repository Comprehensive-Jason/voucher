package io.github.comprehensivejason.voucher

import android.app.admin.DeviceAdminReceiver
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * Voucher's device admin: while it is on, Voucher can't be uninstalled
 * (ADR 0012). It asks for no policies. Devices set up before ADR 0012 made it
 * Device Owner; the Enforcer gives that up on its own.
 */
class VoucherAdminReceiver : DeviceAdminReceiver() {
    override fun onEnabled(context: Context, intent: Intent) {
        EnforcerService.start(context)
    }

    /** Shown on Android's own "Deactivate" prompt, in case the page was reached anyway. */
    override fun onDisableRequested(context: Context, intent: Intent): CharSequence =
        "Voucher stops protecting this device without it. To stop using Voucher, release this device in Rules, Protection instead: it waits for the Morning boundary."
}

/** Starts enforcing again after a restart, before the app is ever opened. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
            EnforcerService.start(context)
        }
    }
}

/** "Tear one" from the notification, a moment, or a widget. */
class ActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != TEAR) return
        val pending = goAsync()
        Thread {
            // Finished before asking: the question can wait on the Ledger, and Android gives a receiver only 10 seconds.
            val torn = try { Enforcer.tear(context) } finally { pending.finish() }
            // A plain no shows on the card the tear redrew; only a missing answer is news.
            when (torn) {
                true -> Questions.askReason(context)
                false -> {}
                null -> Surfaces.tearFailed(context)
            }
        }.start()
    }

    companion object { const val TEAR = "io.github.comprehensivejason.voucher.TEAR" }
}
