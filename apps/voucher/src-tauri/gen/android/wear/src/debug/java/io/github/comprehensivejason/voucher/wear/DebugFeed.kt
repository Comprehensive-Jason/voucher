package io.github.comprehensivejason.voucher.wear

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import kotlin.concurrent.thread

/**
 * Debug builds only: points the watch at a test Ledger in place of the phone,
 * for a watch emulator with no phone paired (see Fallback). Send it again to
 * read the Ledger again.
 *
 *   adb -s <watch> shell am broadcast -n io.github.comprehensivejason.voucher/.wear.DebugFeed \
 *     --es url http://<lan-ip>:8797 --es code VCHR-...
 */
class DebugFeed : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        val url = intent.getStringExtra("url") ?: return
        Fallback.remember(ctx, url, intent.getStringExtra("code"))
        val pending = goAsync()
        thread {
            try {
                Fallback.refresh(ctx)
            } catch (e: Exception) {
                android.util.Log.w("VoucherDebugFeed", "No Glance from $url", e)
            } finally {
                pending.finish()
            }
        }
    }
}
