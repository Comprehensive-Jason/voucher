package io.github.comprehensivejason.voucher

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.os.SystemClock
import android.service.quicksettings.TileService
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Everything outside the app that shows the Bank: the persistent
 * notification, the Quick Settings tile, and the home-screen widgets.
 */
object Surfaces {
    const val STATUS = "status"
    const val MOMENTS = "moments"
    const val NOTICES = "notices"
    const val PLANS = "plans"
    const val STATUS_ID = 1
    /** Moments use 2, the questions 3 and 4. */
    private const val FAILED_ID = 5
    /** The extra that Builder.setRequestPromotedOngoing sets (Notification.EXTRA_REQUEST_PROMOTED_ONGOING). */
    private const val REQUEST_PROMOTED_ONGOING = "android.requestPromotedOngoing"
    @Volatile var last: Decision? = null
    /** Held while the card is posted, so a redraw never posts over a newer pass's card. */
    private val posting = Any()

    /** The card last posted, and whether it was Curfew's: one like it isn't posted again. */
    private var posted: Pair<StatusCard, Boolean>? = null

    private val channelsMade = AtomicBoolean(false)

    fun channels(ctx: Context) {
        if (!channelsMade.compareAndSet(false, true)) return
        val nm = ctx.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(STATUS, "Bank and Unlock", NotificationManager.IMPORTANCE_LOW).apply {
            description = "Your Bank and its Unlock button. Hiding it doesn't stop blocking"
            setShowBadge(false)
        })
        nm.createNotificationChannel(NotificationChannel(MOMENTS, "Moments", NotificationManager.IMPORTANCE_DEFAULT).apply {
            description = "Daily goal met, Bank full, and Streak ended"
        })
        nm.createNotificationChannel(NotificationChannel(NOTICES, "Taps that didn't go through", NotificationManager.IMPORTANCE_DEFAULT).apply {
            description = "A tear or an answer from outside the app that the Ledger didn't confirm"
        })
        nm.createNotificationChannel(NotificationChannel(PLANS, "Plan check-ins", NotificationManager.IMPORTANCE_DEFAULT).apply {
            description = "10 minutes before a plan on your Showing up calendars, a tap there checks in so its time earns Vouchers"
        })
    }

    fun tearIntent(ctx: Context): PendingIntent = PendingIntent.getBroadcast(
        ctx, 1, Intent(ctx, ActionReceiver::class.java).setAction(ActionReceiver.TEAR), PendingIntent.FLAG_IMMUTABLE,
    )

    private fun openIntent(ctx: Context): PendingIntent =
        PendingIntent.getActivity(ctx, 0, Intent(ctx, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)

    /** What the notification says for [d] at [nowMillis]. */
    fun card(ctx: Context, d: Decision?, nowMillis: Long = System.currentTimeMillis()): StatusCard {
        val settings = d?.status?.optJSONObject("settings")
        val zone = runCatching { ZoneId.of(settings?.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
        // Unsigned, unlike the Unlock's end, but it only sets how full the bar starts.
        val startedAt = d?.status?.optJSONObject("unlock")?.optString("started_at")
            ?.let { runCatching { Instant.parse(it).epochSecond }.getOrNull() }
        return StatusCard.of(StatusCard.Input(
            connected = d?.status != null,
            released = d?.released == true,
            curfew = d?.curfew == true,
            curfewEnd = d?.curfewEnd ?: "",
            bank = d?.bank ?: 0,
            bankLimit = d?.bankLimit ?: 0,
            earned = d?.earned ?: 0,
            goal = d?.goal ?: 0,
            unlockMinutes = d?.unlockMinutes ?: 10,
            tearMinutes = d?.tearMinutes(nowMillis / 1000) ?: 10,
            sickLeft = d?.sickLeft,
            tried = d?.let { Store.attempts(ctx, it.day).values.sum() } ?: 0,
            unlockEndsAt = d?.unlockEndsAt,
            unlockStartedAt = startedAt,
            zone = zone,
            nowMillis = nowMillis,
        ))
    }

    private fun night(d: Decision?) = d?.status != null && d.curfew && !d.released

    fun notification(ctx: Context, d: Decision?, c: StatusCard = card(ctx, d)): Notification {
        val b = Notification.Builder(ctx, STATUS)
            .setSmallIcon(R.drawable.ic_voucher)
            .setContentIntent(openIntent(ctx))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setColor(if (night(d)) VoucherColors.NIGHT else VoucherColors.VOUCHER)
            .setContentTitle(c.title)
            .setShowWhen(c.countdownTo != null)
        c.text?.let { b.setContentText(it) }
        c.subText?.let { b.setSubText(it) }
        c.countdownTo?.let { b.setWhen(it).setUsesChronometer(true).setChronometerCountDown(true) }
        // The plain bar, not Android 16's ProgressStyle: it shows in the compact row too,
        // and a plain notification can still be promoted.
        c.progress?.let { (max, value) -> b.setProgress(max, value, false) }
        // A running Unlock is a Live Update: on the lock screen, in the status bar, and in the Now Bar.
        // Set as the extra, as AndroidX does: Builder.setRequestPromotedOngoing arrived only in
        // Android 16 QPR2, and calling it on the first Android 16 release throws.
        if (c.countdownTo != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
            b.addExtras(Bundle().apply { putBoolean(REQUEST_PROMOTED_ONGOING, true) })
        }
        // A tap on the card opens Voucher, so the tear is its only button.
        c.tear?.let { b.addAction(Notification.Action.Builder(null, it, tearIntent(ctx)).build()) }
        return b.build()
    }

    /**
     * Redraws the notification alone, so a running Unlock's bar drains
     * between passes, and returns when to redraw it next, or null once the
     * Unlock is over. With the screen off it skips the redraw but keeps time.
     */
    fun redraw(ctx: Context): Long? {
        val d = last ?: return null
        val c = card(ctx, d)
        val step = StatusCard.stepMillis(c) ?: return null
        if (System.currentTimeMillis() >= (c.countdownTo ?: 0)) return null
        if (!ctx.getSystemService(PowerManager::class.java).isInteractive) return step
        val n = notification(ctx, d, c)
        synchronized(posting) {
            // A pass on another thread may have posted a newer card meanwhile; keep it.
            if (last === d) {
                posted = c to night(d)
                ctx.getSystemService(NotificationManager::class.java).notify(STATUS_ID, n)
            }
        }
        return step
    }

    /**
     * A short note that something tapped outside the app (a tear, an answer)
     * didn't reach the Ledger, so the tap doesn't look done. A tap opens the
     * app; it goes by itself after a minute.
     */
    fun failed(ctx: Context, title: String, text: String) {
        channels(ctx)
        // Its own channel, heard: on the silent Bank channel it would sit
        // collapsed, unseen, after a tap that looked done.
        val b = Notification.Builder(ctx, NOTICES)
            .setSmallIcon(R.drawable.ic_voucher)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setColor(VoucherColors.VOUCHER)
            .setContentIntent(openIntent(ctx))
            .setAutoCancel(true)
            .setTimeoutAfter(60 * 1000L)
        ctx.getSystemService(NotificationManager::class.java).notify(FAILED_ID, b.build())
    }

    /** After a tear from the notification, a widget, or the tile that the Ledger didn't confirm. */
    fun tearFailed(ctx: Context) =
        failed(ctx, "Tear not confirmed", "Your Ledger didn't confirm it, so it may not have gone through. Open Voucher to see your Bank.")

    fun refresh(ctx: Context, d: Decision) {
        channels(ctx)
        val c = card(ctx, d)
        val nm = ctx.getSystemService(NotificationManager::class.java)
        synchronized(posting) {
            last = d
            // The same card again only if it was swiped away.
            if (posted != c to night(d) || nm.activeNotifications.none { it.id == STATUS_ID }) {
                posted = c to night(d)
                nm.notify(STATUS_ID, notification(ctx, d, c))
            }
        }
        // Whoever ran the pass (the service, a tear from the notification, tile,
        // widget, or watch), a running Unlock's bar starts draining now.
        EnforcerService.countdown(StatusCard.stepMillis(c))
        WatchLink.send(ctx, d)
        runCatching { TileService.requestListeningState(ctx, ComponentName(ctx, TearTileService::class.java)) }
        // The widgets, every size of each: only when what they show has
        // changed, and every 5 minutes in case one lost its drawing.
        val shows = shows(d)
        val now = SystemClock.elapsedRealtime()
        if (shows == drawn && now - drawnAt < 5 * 60_000) return
        VoucherWidget.updateAll(ctx, d)
        drawn = shows
        drawnAt = now
    }

    /** What the widgets were last drawn from, and when. */
    @Volatile private var drawn: String? = null
    @Volatile private var drawnAt = 0L

    /** Parts of the status that change by the minute and show on none. */
    private val UNSEEN = setOf("last_seen", "room_before_curfew")

    private fun shows(d: Decision): String {
        val status = d.status?.let { s -> JSONObject(s, s.keys().asSequence().filterNot { it in UNSEEN }.toList().toTypedArray()) }
        return "${d.unlockEndsAt}|${d.curfew}|${d.released}|${d.day}|$status"
    }
}
