package io.github.comprehensivejason.voucher.wear

import android.content.Context

/** Release builds: nothing stands in for the phone (debug builds can use a test Ledger). */
object Fallback {
    fun standsIn(ctx: Context): Boolean = false
    fun ask(ctx: Context, path: String, data: ByteArray): String? = null
}
