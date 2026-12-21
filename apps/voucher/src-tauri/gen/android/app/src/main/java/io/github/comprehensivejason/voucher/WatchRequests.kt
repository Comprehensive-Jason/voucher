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
            // A watch that got no answer asks again with the same id: it gets
            // the first ask's answer, so one drag never spends two Vouchers.
            val id = String(data).takeIf { it.isNotEmpty() }
            id?.let { answers[it] }?.let { return@call it.toByteArray() }
            // The Ledger decides: what the phone last heard may be from before Curfew ended or a Voucher was earned.
            val app = applicationContext
            val torn = Enforcer.redeem(app)
            // The watch gets its answer as soon as the Ledger gives one; the
            // pass that applies the tear runs next, on its own thread, so
            // the watch's next ask isn't kept waiting behind it either.
            if (torn != null) ticks.execute { runCatching { Enforcer.tick(app) } }
            val answer = if (torn == true) Glance.TORN else "no"
            // No answer isn't kept: the watch's next ask tries the Ledger again,
            // with the same tear id, so it still can't spend twice.
            if (id != null && torn != null) answers[id] = answer
            answer.toByteArray()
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
        val ticks = Executors.newSingleThreadExecutor()
        /** The last answers to the watch's tears, by id; only `work` touches it. */
        val answers = object : LinkedHashMap<String, String>() {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, String>) = size > 32
        }
    }
}
