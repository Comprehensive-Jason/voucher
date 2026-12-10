package io.github.comprehensivejason.voucher

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.util.Log

/**
 * Keeps the Enforcer running while the app is closed: a pass every 30
 * seconds, and one the moment an Unlock ends. It owns the persistent
 * notification, which Android requires of a long-running service, and
 * redraws it every few seconds of an Unlock so its bar drains.
 */
class EnforcerService : Service() {
    private lateinit var thread: HandlerThread
    private lateinit var handler: Handler

    /** Set when something asked for a pass, rather than the 30 seconds being up: it reports everything. */
    @Volatile private var asked = false

    private val loop = object : Runnable {
        override fun run() {
            val everything = asked
            asked = false
            val d = runCatching { Enforcer.tick(this@EnforcerService, everything) }
                .onFailure { Log.w("VoucherEnforcer", "pass failed", it) }.getOrNull()
            handler.removeCallbacks(this)
            // Next pass in 30 s, or just after the Unlock ends if that is sooner.
            val untilEnd = d?.unlockEndsAt?.let { it * 1000 - System.currentTimeMillis() + 1000 }
            handler.postDelayed(this, listOfNotNull(30_000L, untilEnd?.takeIf { it > 0 }).min())
        }
    }

    /** Redraws a running Unlock's bar between passes, without asking the Ledger anything. */
    private val redraw = object : Runnable {
        override fun run() {
            handler.removeCallbacks(this)
            runCatching { Surfaces.redraw(this@EnforcerService) }
                .onFailure { Log.w("VoucherEnforcer", "redraw failed", it) }.getOrNull()
                ?.let { handler.postDelayed(this, it) }
        }
    }

    override fun onCreate() {
        super.onCreate()
        Surfaces.channels(this)
        startForeground(Surfaces.STATUS_ID, Surfaces.notification(this, Surfaces.last), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        thread = HandlerThread("voucher-enforcer").also { it.start() }
        handler = Handler(thread.looper)
        running = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Every start asks for a pass now: after a tear, a boot, or opening the app.
        asked = true
        handler.post(loop)
        return START_STICKY
    }

    override fun onDestroy() {
        running = null
        // A redraw already due would post a card no service owns any more.
        handler.removeCallbacks(redraw)
        thread.quitSafely()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        @Volatile private var running: EnforcerService? = null

        /**
         * Redraws the notification every [stepMillis] from now, or stops
         * redrawing it if null. Called after every pass, whoever ran it.
         */
        fun countdown(stepMillis: Long?) {
            val s = running ?: return
            s.handler.post {
                s.handler.removeCallbacks(s.redraw)
                stepMillis?.let { s.handler.postDelayed(s.redraw, it) }
            }
        }

        /**
         * Starts the Enforcer, or asks it for a pass if it is running. Android
         * refuses a foreground service started from the background (a widget
         * update in a process that has just started, for one), so a refusal
         * returns false rather than crashing the app; the next allowed start,
         * such as the boot broadcast or opening Voucher, starts it instead.
         */
        fun start(ctx: Context): Boolean = try {
            ctx.startForegroundService(Intent(ctx, EnforcerService::class.java))
            true
        } catch (e: ForegroundServiceStartNotAllowedException) {
            Log.w("VoucherEnforcer", "not allowed to start the Enforcer from the background now", e)
            false
        }
    }
}
