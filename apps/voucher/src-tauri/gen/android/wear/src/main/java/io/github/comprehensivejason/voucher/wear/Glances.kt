package io.github.comprehensivejason.voucher.wear

import android.content.Context
import android.content.SharedPreferences
import android.net.Uri
import androidx.wear.tiles.TileService
import com.google.android.gms.wearable.DataMapItem
import com.google.android.gms.wearable.Wearable
import io.github.comprehensivejason.voucher.watch.Glance
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import org.json.JSONObject

/** The last Glance the phone sent, kept on the watch so the app and Tile can draw at once. */
object Glances {
    private const val PREFS = "glance"
    private const val SEEN = "seen"

    private fun prefs(ctx: Context) = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun last(ctx: Context): Glance? =
        prefs(ctx).getString(Glance.KEY, null)
            ?.let { runCatching { Glance.fromJson(JSONObject(it)) }.getOrNull() }

    /** The last Glance, then each new one the phone sends. */
    fun flow(ctx: Context): Flow<Glance?> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
            if (key == Glance.KEY) trySend(last(ctx))
        }
        prefs(ctx).registerOnSharedPreferenceChangeListener(listener)
        trySend(last(ctx))
        awaitClose { prefs(ctx).unregisterOnSharedPreferenceChangeListener(listener) }
    }

    /** Keeps a Glance the phone sent and redraws the Tile. */
    fun keep(ctx: Context, json: String) {
        prefs(ctx).edit().putString(Glance.KEY, json).apply()
        // The application context, since a receiver's own may not bind to the Tile.
        TileService.getUpdater(ctx.applicationContext).requestUpdate(BankTileService::class.java)
    }

    /** Notes that the phone is in reach now, so a stale Glance can say when it was current. */
    fun seen(ctx: Context) = prefs(ctx).edit().putLong(SEEN, System.currentTimeMillis()).apply()

    /** When the phone was last in reach, in milliseconds; 0 when never. */
    fun lastSeen(ctx: Context): Long = prefs(ctx).getLong(SEEN, 0)

    /** Asks the data layer for the phone's last Glance, for a watch that missed it (just installed). */
    fun fetch(ctx: Context) {
        val uri = Uri.Builder().scheme("wear").path(Glance.PATH).build()
        Wearable.getDataClient(ctx).getDataItems(uri).addOnSuccessListener { items ->
            val json = items.firstOrNull()?.let { DataMapItem.fromDataItem(it).dataMap.getString(Glance.KEY) }
            items.release()
            if (json != null) keep(ctx, json)
        }
    }
}
