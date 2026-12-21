package io.github.comprehensivejason.voucher

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log

/**
 * Keeps the Enforcer running while the app is closed: a pass every 30
 * seconds, and one the moment an Unlock ends, a minute of Focused time is
 * up, or the screen comes on. While the screen is on it also follows the
 * Ledger, so whatever changes there shows here at once. It owns the persistent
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
            // Next pass in 30 s, or just after the Unlock ends or a Focused minute is up if that is sooner.
            // On the clock the pass judges the Unlock by, so a phone clock running ahead can't spin it.
            val untilEnd = d?.unlockEndsAt?.let { it * 1000 - TrustedClock.nowMillis(this@EnforcerService) + 1000 }
            val untilMinute = Enforcer.untilMinute?.let { it + 500 }
            // An Unlock that ended while the pass ran is acted on at once, not 30 s later.
            handler.postDelayed(this, listOfNotNull(30_000L, untilEnd?.coerceAtLeast(0), untilMinute).min())
            synchronized(following) { following.notifyAll() }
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

    /** Notified when there may be something to follow: a pass has run, or the screen has come on. */
    private val following = Object()

    /** Follows the Ledger for as long as the screen is on (see [Enforcer.follow]). */
    private val follower = Thread({
        val power = getSystemService(PowerManager::class.java)
        try {
            while (true) {
                val began = SystemClock.elapsedRealtime()
                val heard = power.isInteractive && runCatching { Enforcer.follow(this) }
                    .onFailure { if (it is InterruptedException) throw it; Log.w("VoucherEnforcer", "following failed", it) }.getOrDefault(false)
                if (Thread.interrupted()) return@Thread
                // After an answer, at least half a second until the next; with nothing to follow, until there may be.
                if (heard) Thread.sleep((began + 500 - SystemClock.elapsedRealtime()).coerceAtLeast(0))
                else synchronized(following) { following.wait() }
            }
        } catch (e: InterruptedException) {
            // The service has stopped.
        }
    }, "voucher-follower")

    private val screenOn = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // The time to the next pass stood still while the device slept.
            handler.post(loop)
        }
    }

    override fun onCreate() {
        super.onCreate()
        Surfaces.channels(this)
        startForeground(Surfaces.STATUS_ID, Surfaces.notification(this, Surfaces.last), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        thread = HandlerThread("voucher-enforcer").also { it.start() }
        handler = Handler(thread.looper)
        running = this
        follower.start()
        registerReceiver(screenOn, IntentFilter(Intent.ACTION_SCREEN_ON), RECEIVER_NOT_EXPORTED)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Every start asks for a pass now: after a tear, a boot, or opening the app.
        asked = true
        handler.post(loop)
        return START_STICKY
    }

    override fun onDestroy() {
        running = null
        unregisterReceiver(screenOn)
        follower.interrupt()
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
