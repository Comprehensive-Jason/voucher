package io.github.comprehensivejason.voucher.wear

import com.google.android.gms.wearable.DataEvent
import com.google.android.gms.wearable.DataEventBuffer
import com.google.android.gms.wearable.DataMapItem
import com.google.android.gms.wearable.WearableListenerService
import io.github.comprehensivejason.voucher.watch.Glance

/** Woken by Wear OS when the phone sends a new Glance. */
class GlanceListener : WearableListenerService() {
    override fun onDataChanged(events: DataEventBuffer) {
        events.filter { it.type == DataEvent.TYPE_CHANGED && it.dataItem.uri.path == Glance.PATH }
            .mapNotNull { DataMapItem.fromDataItem(it.dataItem).dataMap.getString(Glance.KEY) }
            .lastOrNull()
            ?.let {
                Glances.keep(this, it)
                // The phone just sent it, so it's current now, app open or not.
                Glances.seen(this)
            }
    }
}
