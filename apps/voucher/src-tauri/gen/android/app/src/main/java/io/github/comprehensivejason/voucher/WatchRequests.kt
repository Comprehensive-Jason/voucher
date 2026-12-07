package io.github.comprehensivejason.voucher

import com.google.android.gms.tasks.Task
import com.google.android.gms.tasks.Tasks
import com.google.android.gms.wearable.WearableListenerService
import io.github.comprehensivejason.voucher.watch.Glance
import java.util.concurrent.Executors

/**
 * Answers the Galaxy Watch app. The watch holds no access code, so it asks the
 * phone to tear a Voucher (the same Redeem as the notification and the Quick
 * Settings tile) and to send a "Why now?" answer. The watch asks "Why now?"
 * itself, so a tear from it raises no question notification here.
 */
class WatchRequests : WearableListenerService() {
    override fun onRequest(nodeId: String, path: String, data: ByteArray): Task<ByteArray>? = when (path) {
        Glance.TEAR -> Tasks.call(work) {
            // Refused here only when the phone already knows it can't; else the Ledger decides.
            val d = Surfaces.last
            val app = applicationContext
            val torn = if (d != null && (d.curfew || d.bank == 0)) null else Enforcer.redeem(app)
            // The watch gets its answer as soon as the Ledger gives one; the
            // pass that applies the tear runs next, so it isn't kept waiting.
            if (torn != null) work.execute { runCatching { Enforcer.tick(app) } }
            (if (torn == true) Glance.TORN else "no").toByteArray()
        }
        Glance.REASON -> Tasks.call(work) {
            val answer = String(data).takeIf { it in Glance.REASONS }
            (if (answer != null && Questions.reason(this, answer)) "ok" else "no").toByteArray()
        }
        else -> null
    }

    private companion object {
        /** The Ledger is reached over the network, so off the main thread. */
        val work = Executors.newSingleThreadExecutor()
    }
}
