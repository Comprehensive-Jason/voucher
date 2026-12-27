package io.github.comprehensivejason.voucher

import android.content.Context
import android.os.SystemClock

/**
 * The time the Enforcer goes by, which setting the phone's clock back can't
 * turn back. Without Device Owner Voucher can't lock the date and time
 * settings (ADR 0012), so an Unlock or Curfew judged by the wall clock alone
 * could be stretched by winding it back.
 *
 * The Ledger's clock decides whenever it has answered recently (every reply
 * carries a Date header); since then, Android's since-boot timer, which no
 * setting changes, counts on from it. Without the Ledger, the time never goes
 * below the last time this clock gave, plus the since-boot time since then.
 */
object TrustedClock {
    /** A known time ([at], ms since 1970) and the since-boot timer then ([elapsed], ms). */
    data class Mark(val at: Long, val elapsed: Long)

    /**
     * The trusted time, from the wall clock, the since-boot timer, this
     * clock's last answer, and the Ledger's last Date header, which is held in
     * memory, so never from before a restart. A since-boot timer below the
     * last answer's means the phone restarted since, so it only sets a floor.
     */
    fun trusted(wall: Long, elapsed: Long, last: Mark?, ledger: Mark?): Long {
        if (ledger != null) return ledger.at + (elapsed - ledger.elapsed)
        if (last == null) return wall
        return if (elapsed >= last.elapsed) maxOf(wall, last.at + (elapsed - last.elapsed)) else maxOf(wall, last.at)
    }

    /** The trusted time now, in ms since 1970. */
    @Synchronized
    fun nowMillis(ctx: Context): Long {
        val prefs = ctx.getSharedPreferences("voucher", Context.MODE_PRIVATE)
        val elapsed = SystemClock.elapsedRealtime()
        val last = if (prefs.contains("clock_at")) Mark(prefs.getLong("clock_at", 0), prefs.getLong("clock_elapsed", 0)) else null
        val now = trusted(System.currentTimeMillis(), elapsed, last, LedgerClient.lastDate)
        prefs.edit().putLong("clock_at", now).putLong("clock_elapsed", elapsed).apply()
        return now
    }

    fun nowSeconds(ctx: Context): Long = nowMillis(ctx) / 1000
}
