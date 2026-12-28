package io.github.comprehensivejason.voucher

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent

/**
 * The moment notifications: the Daily goal met, the Bank full, and a Streak
 * that ended. Each fires once per Day, and only the newest is kept: a later
 * one replaces whichever is still showing. "Bank full" also goes once the Bank
 * has room again or Curfew starts, so its Unlock button never outstays it.
 */
object Moments {
    private const val ID = 2

    private fun full(d: Decision) = d.bankLimit > 0 && d.bank >= d.bankLimit && !d.curfew

    /** Clears "Bank full" once that's no longer so, unless a newer moment has replaced it. */
    fun clearFull(ctx: Context, d: Decision) {
        if (d.status == null || full(d)) return
        synchronized(this) {
            if (!Store.fullShown(ctx)) return
            Store.setFullShown(ctx, false)
            ctx.getSystemService(NotificationManager::class.java).cancel(ID)
        }
    }

    fun check(ctx: Context, d: Decision) {
        // Not while notifications are off, so a moment isn't spent unseen.
        if (d.status == null || !Permissions.notifications(ctx)) return
        // A sick Day doesn't count toward the Streak, so meeting its goal is no moment.
        if (d.sickLeft == null && d.goal > 0 && d.earned >= d.goal && Store.once(ctx, "goal-${d.day}")) {
            post(ctx, "Daily goal met", "${d.earned} of ${d.goal} today. Your streak is now ${d.streak} ${if (d.streak == 1) "day" else "days"}.")
        } else if (full(d) && Store.once(ctx, "full-${d.day}")) {
            post(ctx, "Bank full", "Anything you earn now is lost. A good moment for a break.", full = true, tearMinutes = d.tearMinutes(System.currentTimeMillis() / 1000))
        }
        // A Streak ended if yesterday missed its goal while the day before met it,
        // or carried it as a sick Day. A sick yesterday ends nothing.
        // Spent once both Days are read: no connection, or no answer, looks again next time.
        val key = "lost-check-${d.day}"
        val c = Store.connection(ctx)
        if (d.streak == 0 && c != null && Store.checking(ctx, key)) {
            Thread {
                runCatching {
                    val day = java.time.LocalDate.parse(d.day)
                    val yesterday = LedgerClient.get(c, "/day?date=${day.minusDays(1)}")
                    val before = LedgerClient.get(c, "/day?date=${day.minusDays(2)}")
                    Store.checked(ctx, key)
                    val ended = before.optInt("streak")
                    if (yesterday.isNull("sick") && !yesterday.optBoolean("goal_met") && (before.optBoolean("goal_met") || !before.isNull("sick")) && ended > 0) {
                        post(ctx, "Streak ended at $ended ${if (ended == 1) "day" else "days"}",
                            "Yesterday: ${yesterday.optInt("earned")} of ${yesterday.optInt("goal")}. Today starts a new one.")
                    }
                }.onFailure { Store.unchecked(key) }
            }.start()
        }
    }

    private fun post(ctx: Context, title: String, text: String, full: Boolean = false, tearMinutes: Int = 0) {
        val open = PendingIntent.getActivity(ctx, 0, Intent(ctx, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val builder = Notification.Builder(ctx, Surfaces.MOMENTS)
            .setSmallIcon(R.drawable.ic_voucher)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setContentIntent(open)
            .setAutoCancel(true)
            .setColor(VoucherColors.VOUCHER)
        if (tearMinutes > 0) builder.addAction(Notification.Action.Builder(null, "Unlock $tearMinutes min", Surfaces.tearIntent(ctx)).build())
        builder.addAction(Notification.Action.Builder(null, "Open", open).build())
        synchronized(this) {
            Store.setFullShown(ctx, full)
            ctx.getSystemService(NotificationManager::class.java).notify(ID, builder.build())
        }
    }
}
