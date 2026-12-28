package io.github.comprehensivejason.voucher

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * What the Bank and Unlock notification says, worked out from plain values
 * so it can be checked without a phone. [Surfaces.notification] draws it.
 */
data class StatusCard(
    val title: String,
    val text: String?,
    /** The small grey word beside the app name, or null for none. */
    val subText: String?,
    /** The bar as (max, value), or null for no bar. */
    val progress: Pair<Int, Int>?,
    /** When the countdown in the header reaches zero, in ms since 1970, or null for no countdown.
     *  With one, the notification is a Live Update too (Android 16). */
    val countdownTo: Long?,
    /** The tear button's label, or null for none. */
    val tear: String?,
) {
    data class Input(
        val connected: Boolean,
        val released: Boolean,
        val curfew: Boolean,
        val curfewEnd: String,
        val bank: Int,
        val bankLimit: Int,
        val earned: Int,
        val goal: Int,
        val unlockMinutes: Int,
        /** What tearing one now would add: less than [unlockMinutes] close to Curfew, 0 once nothing fits. */
        val tearMinutes: Int,
        /** How many more a sick Day can tear; null when today isn't one. */
        val sickLeft: Int?,
        /** Paused-app attempts this Day. */
        val tried: Int,
        val unlockEndsAt: Long?,
        /** When this run of stacked Vouchers began, in Unix seconds, if the Ledger said. */
        val unlockStartedAt: Long?,
        val zone: ZoneId,
        val nowMillis: Long,
    )

    companion object {
        private val HM = DateTimeFormatter.ofPattern("HH:mm")

        fun of(i: Input): StatusCard {
            if (!i.connected) return StatusCard("Connecting to your Ledger", null, null, null, null, null)
            val vouchers = "${i.bank} ${if (i.bank == 1) "voucher" else "vouchers"}"
            // The goal bar is unlabelled in the compact row, so the header names it.
            // A sick Day has no goal to meet, so what it can still tear takes its place.
            val goalLabel = if (i.sickLeft != null) "Sick Day · ${i.sickLeft} left" else if (i.goal > 0) "${i.earned} of ${i.goal} today" else null
            val goalBar = if (i.goal > 0 && i.sickLeft == null) i.goal to i.earned.coerceIn(0, i.goal) else null
            val attempts = if (i.tried > 0) "Paused apps tried ${i.tried} ${if (i.tried == 1) "time" else "times"}" else null
            val canTear = i.bank > 0 && !i.curfew && !i.released && i.tearMinutes > 0
            // One word per state: the title says it, so the header and body don't again.
            return when {
                i.released -> StatusCard("Not blocking on this device", "Released in Rules", null, null, null, null)
                i.curfew -> StatusCard(
                    "Curfew until ${i.curfewEnd.take(5)}",
                    if (i.bank > 0) "$vouchers kept for the morning" else "Sleep well",
                    null, null, null, null,
                )
                i.unlockEndsAt != null -> {
                    val endsMillis = i.unlockEndsAt * 1000
                    val left = ((endsMillis - i.nowMillis) / 1000).coerceAtLeast(0)
                    // The bar drains over the whole run, stacked Vouchers included. A start
                    // the Ledger didn't record (sent as 1970) or no start falls back to one
                    // Voucher's length, or what is left if that is longer.
                    val total = i.unlockStartedAt?.takeIf { it > 0 }?.let { i.unlockEndsAt - it }
                        ?.takeIf { it in 1..Int.MAX_VALUE }
                        ?: maxOf(i.unlockMinutes * 60L, left, 1L)
                    val locks = Instant.ofEpochSecond(i.unlockEndsAt).atZone(i.zone).format(HM)
                    StatusCard(
                        title = "Unlocked",
                        // What's left to stack, beside the button that stacks it. No header
                        // word: next to the countdown, a second HH:mm reads as a clock time.
                        text = "Locks $locks · ${if (i.bank > 0) "$vouchers banked" else "Bank empty"}",
                        subText = null,
                        progress = total.toInt() to left.coerceAtMost(total).toInt(),
                        countdownTo = endsMillis,
                        tear = if (canTear) "Add ${i.tearMinutes} min" else null,
                    )
                }
                else -> StatusCard(
                    title = if (i.bank >= i.bankLimit && i.bankLimit > 0) "Bank full: $vouchers" else "$vouchers banked",
                    text = attempts,
                    subText = goalLabel,
                    progress = goalBar,
                    countdownTo = null,
                    tear = if (canTear) "Unlock ${i.tearMinutes} min" else null,
                )
            }
        }

        /**
         * How often to redraw a running Unlock's bar: about 300 steps over the
         * run, between 1 and 10 seconds apart, so a 10-minute Unlock moves every 2 s.
         */
        fun stepMillis(card: StatusCard): Long? {
            val (max, _) = card.progress ?: return null
            if (card.countdownTo == null) return null
            return (max * 1000L / 300).coerceIn(1_000L, 10_000L)
        }
    }
}
