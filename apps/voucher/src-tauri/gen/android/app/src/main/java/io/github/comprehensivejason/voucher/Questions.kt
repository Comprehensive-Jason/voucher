package io.github.comprehensivejason.voucher

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import io.github.comprehensivejason.voucher.watch.Glance
import org.json.JSONObject

/**
 * The two one-tap questions Voucher asks outside the app: at Curfew, "Did
 * today go the way you wanted?", and just after an Unlock from the
 * notification, tile, or widget, "Why now?". Both are skippable, and neither
 * earns or costs anything. Ignoring one records nothing, except that a tear
 * carrying on an Unlock keeps the last reason (the Ledger does that), so it
 * asks "Still bored?" instead. An
 * answer to the Curfew question turns its notification into the optional "Anything new
 * today?", whose "Add a Marker" opens the app on the Curfew sheet's Marker
 * chips (it doesn't fit beside the three answers). Swiping it away skips it.
 * Answered in the app instead, here or on another device, it's cleared.
 */
object Questions {
    private const val CHANNEL = "questions"
    private const val VERDICT_ID = 3
    private const val REASON_ID = 4
    const val VERDICT = "io.github.comprehensivejason.voucher.VERDICT"
    const val REASON = "io.github.comprehensivejason.voucher.REASON"
    /** Curfew indigo (--night). */
    private val NIGHT = VoucherColors.NIGHT

    private fun channel(ctx: Context) {
        ctx.getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, "Questions", NotificationManager.IMPORTANCE_DEFAULT).apply {
                description = "The Curfew question and Why now?, each one tap and skippable"
            },
        )
    }

    /** Asks the Curfew question once a Day, when Curfew starts, unless the app already has an answer. */
    fun check(ctx: Context, d: Decision) {
        if (d.status == null || !d.curfew || d.released) return
        // Not while notifications are off, so tonight's question still comes once they're allowed.
        if (!Permissions.notifications(ctx)) return
        // Spent once the Ledger has said whether there's an answer: no connection,
        // or no answer from it, asks again next time.
        val key = "verdict-${d.day}"
        val c = Store.connection(ctx) ?: return
        if (!Store.checking(ctx, key)) return
        Thread {
            runCatching {
                val answered = LedgerClient.getArray(c, "/history?days=1").optJSONObject(0)?.let { !it.isNull("verdict") } ?: false
                Store.checked(ctx, key)
                if (!answered) postVerdict(ctx, d.day)
            }.onFailure { Store.unchecked(key) }
        }.start()
    }

    /** Clears the Curfew question once the Ledger's status has its Day's answer, given in the app or on another device. */
    fun clearAnswered(ctx: Context, status: JSONObject) {
        val day = answeredDay(status) ?: return
        synchronized(this) {
            if (Store.askedDay(ctx) != day) return
            Store.setAskedDay(ctx, null)
            ctx.getSystemService(NotificationManager::class.java).cancel(VERDICT_ID)
        }
    }

    /** The Ledger's current Day if its Curfew question has an answer; null if not, or from an older Ledger, which doesn't say. */
    private fun answeredDay(status: JSONObject): String? {
        val today = status.optJSONObject("today") ?: return null
        return if (today.isNull("verdict")) null else today.optString("day").ifEmpty { null }
    }

    /** The Curfew question; [failed] when the Ledger didn't confirm an answer ([refused] when it turned it down), so it's asked again. */
    private fun postVerdict(ctx: Context, day: String, failed: Boolean = false, refused: Boolean = false) {
        channel(ctx)
        val b = Notification.Builder(ctx, CHANNEL)
            .setSmallIcon(R.drawable.ic_voucher)
            .setContentTitle("Did today go the way you wanted?")
            .setContentText(when {
                refused -> "Not saved: your Ledger didn't take it. Try again, or let it go."
                failed -> "Not confirmed: your Ledger didn't answer. Try again, or let it go."
                else -> "One tap, or let it go."
            })
            .setOnlyAlertOnce(true)
            .setColor(NIGHT)
            .setContentIntent(openSheet(ctx, "verdict", 13))
            .setAutoCancel(true)
            .setTimeoutAfter(6 * 60 * 60 * 1000L)
        listOf("yes" to "Yes", "mostly" to "Mostly", "no" to "No").forEachIndexed { i, (value, label) ->
            val intent = Intent(ctx, QuestionReceiver::class.java).setAction(VERDICT)
                .putExtra("day", day).putExtra("answer", value)
            val pi = PendingIntent.getBroadcast(ctx, 10 + i, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            b.addAction(Notification.Action.Builder(null, label, pi).build())
        }
        synchronized(this) {
            Store.setAskedDay(ctx, day)
            ctx.getSystemService(NotificationManager::class.java).notify(VERDICT_ID, b.build())
        }
    }

    /**
     * After an answer: anything new today? "Add a Marker" (and a tap) opens
     * the app's Marker chips, the step that follows the answer there too.
     */
    private fun askMarker(ctx: Context) {
        val marker = openSheet(ctx, "marker", 14)
        val text = "Optional: add a Marker for anything new today, such as a new dose or an exam."
        val b = Notification.Builder(ctx, CHANNEL)
            .setSmallIcon(R.drawable.ic_voucher)
            .setContentTitle("Kept. Anything new today?")
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setColor(NIGHT)
            .setContentIntent(marker)
            .setAutoCancel(true)
            .setOnlyAlertOnce(true)
            .setTimeoutAfter(60 * 60 * 1000L)
            .addAction(Notification.Action.Builder(null, "Add a Marker", marker).build())
        ctx.getSystemService(NotificationManager::class.java).notify(VERDICT_ID, b.build())
    }

    /** Opens the app on the Curfew sheet: "verdict" asks the question, "marker" goes to the Marker chips. */
    private fun openSheet(ctx: Context, ask: String, code: Int): PendingIntent =
        PendingIntent.getActivity(ctx, code, Intent(ctx, MainActivity::class.java).putExtra("route", "/?ask=$ask"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    /** After an Unlock from outside the app, and the pass that read the Ledger after it: why now? Gone after three minutes if ignored. Off the main thread. */
    fun askReason(ctx: Context) {
        channel(ctx)
        // The Ledger knows the answers given on every device. A slow one doesn't
        // hold the question up: the last ones heard do, and its reply is kept for next time.
        val app = ctx.applicationContext
        val latest = Thread { runCatching { Store.setReasonsGiven(app, reasonsGiven(app)) } }
        latest.start()
        latest.join(1500)
        val b = Notification.Builder(ctx, CHANNEL)
            .setSmallIcon(R.drawable.ic_voucher)
            .setAutoCancel(true)
            .setTimeoutAfter(3 * 60 * 1000L)
        WhyNow.draw(ctx, b, Store.reasonsGiven(ctx), Glance.keptReason(Store.lastStatus(ctx))) { reason ->
            val intent = Intent(ctx, QuestionReceiver::class.java).setAction(REASON).putExtra("answer", reason.label)
            PendingIntent.getBroadcast(ctx, 20 + WhyNow.ALL.indexOf(reason), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        }
        ctx.getSystemService(NotificationManager::class.java).notify(REASON_ID, b.build())
    }

    /** The "Why now?" answers of the last [WhyNow.DAYS] Days, oldest first. Throws without the Ledger's reply. */
    private fun reasonsGiven(ctx: Context): List<String> {
        val c = Store.connection(ctx) ?: throw IllegalStateException("no Ledger")
        val days = LedgerClient.getArray(c, "/history?days=${WhyNow.DAYS}")
        return (0 until days.length()).flatMap { d ->
            // An older Ledger lists none.
            val given = days.getJSONObject(d).optJSONArray("reasons") ?: return@flatMap emptyList()
            (0 until given.length()).map { given.getJSONArray(it).getString(1) }
        }
    }

    /** Sends a tapped answer to the Ledger and clears the question. */
    fun answer(ctx: Context, intent: Intent) {
        val c = Store.connection(ctx) ?: return
        val answer = intent.getStringExtra("answer") ?: return
        when (intent.action) {
            VERDICT -> {
                val day = intent.getStringExtra("day") ?: return
                // From here this answer decides what the notification becomes, so the
                // status it changes doesn't clear the "Anything new today?" that follows.
                synchronized(this) { Store.setAskedDay(ctx, null) }
                val code = runCatching { LedgerClient.post(c, "/verdict", JSONObject().put("day", day).put("verdict", answer)) }.getOrNull()
                // "Kept" only once the Ledger kept it; otherwise the question stays.
                if (code == 200) askMarker(ctx) else postVerdict(ctx, day, failed = true, refused = code != null && code in 400..499)
            }
            REASON -> reason(ctx, answer)
        }
    }

    /** Sends a "Why now?" answer (from the notification or the watch) and clears the question. */
    fun reason(ctx: Context, answer: String): Boolean {
        val c = Store.connection(ctx) ?: return false
        val code = runCatching { LedgerClient.post(c, "/reason", JSONObject().put("reason", answer.lowercase())) }.getOrNull()
        ctx.getSystemService(NotificationManager::class.java).cancel(REASON_ID)
        return code == 200
    }
}

/** A tap on one of the questions' answers. */
class QuestionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        Thread {
            try { Questions.answer(context, intent) } finally { pending.finish() }
        }.start()
    }
}
