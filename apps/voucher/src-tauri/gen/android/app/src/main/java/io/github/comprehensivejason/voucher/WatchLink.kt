package io.github.comprehensivejason.voucher

import android.content.Context
import com.google.android.gms.wearable.PutDataMapRequest
import com.google.android.gms.wearable.Wearable
import io.github.comprehensivejason.voucher.watch.Glance

/**
 * Sends the watch its Glance (watchlink/) whenever it changes. It goes through
 * Wear OS's own phone-to-watch link, which keeps the last one for the watch
 * until it's next in reach. Without Google Play services, or without a watch,
 * this quietly does nothing.
 */
object WatchLink {
    @Volatile private var sent: String? = null

    fun send(ctx: Context, d: Decision) {
        val status = d.status ?: return
        val json = Glance.of(status, d.unlockEndsAt, d.curfew, d.released, TrustedClock.nowSeconds(ctx)).toJson().toString()
        if (json == sent) return
        runCatching {
            val request = PutDataMapRequest.create(Glance.PATH)
                .apply { dataMap.putString(Glance.KEY, json) }
                .asPutDataRequest()
                .setUrgent()
            Wearable.getDataClient(ctx.applicationContext).putDataItem(request)
                .addOnSuccessListener { sent = json }
        }
    }
}
