package io.github.comprehensivejason.voucher.wear

import android.content.Context
import com.google.android.gms.wearable.CapabilityClient
import com.google.android.gms.wearable.Wearable
import io.github.comprehensivejason.voucher.watch.Glance
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.tasks.await
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * The phone running Voucher, found by its Wear OS capability (wear.xml in the
 * phone app). The watch asks it to tear a Voucher and to send "Why now?"
 * answers; it never reaches the Ledger itself.
 */
object Phone {
    /** How long to wait for the phone, which waits in turn for the Ledger. */
    private const val PATIENCE_MS = 15_000L

    private suspend fun node(ctx: Context): String? = runCatching {
        val nodes = Wearable.getCapabilityClient(ctx)
            .getCapability(Glance.PHONE, CapabilityClient.FILTER_REACHABLE).await().nodes
        (nodes.firstOrNull { it.isNearby } ?: nodes.firstOrNull())?.id
    }.getOrNull()

    /** Whether the phone is in reach now, then each change. */
    fun reachable(ctx: Context): Flow<Boolean> = callbackFlow {
        val client = Wearable.getCapabilityClient(ctx)
        val listener = CapabilityClient.OnCapabilityChangedListener { info ->
            val inReach = info.nodes.isNotEmpty() || Fallback.standsIn(ctx)
            if (inReach) Glances.seen(ctx)
            trySend(inReach)
        }
        client.addListener(listener, Glance.PHONE)
        launch {
            val inReach = node(ctx) != null || Fallback.standsIn(ctx)
            if (inReach) Glances.seen(ctx)
            send(inReach)
        }
        awaitClose { client.removeListener(listener, Glance.PHONE) }
    }

    /** ask's answer when no phone was in reach, so the request was never sent. */
    const val UNSENT = "unsent"

    /** Asks the phone (Glance.TEAR or Glance.REASON); UNSENT when no phone was
     *  in reach, and null when one was asked but didn't answer. */
    suspend fun ask(ctx: Context, path: String, data: ByteArray = ByteArray(0)): String? {
        val node = node(ctx)
            ?: return if (Fallback.standsIn(ctx)) withContext(Dispatchers.IO) { Fallback.ask(ctx, path, data) } else UNSENT
        return withTimeoutOrNull(PATIENCE_MS) {
            runCatching { String(Wearable.getMessageClient(ctx).sendRequest(node, path, data).await()) }.getOrNull()
        }
    }
}
