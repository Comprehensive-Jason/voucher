package io.github.comprehensivejason.voucher.watch

import io.github.comprehensivejason.voucher.VoucherColors
import org.json.JSONArray
import org.json.JSONObject
import java.text.NumberFormat
import java.util.Locale

/**
 * What the watch shows, as the phone sends it: the Bank, the running Unlock,
 * Curfew, and Today (every switched-on source, the Daily goal, and the
 * Streak). The phone works it out from the Ledger's last answer and sends it
 * over Wear OS's own phone-to-watch link, so the watch never talks to the
 * Ledger and holds no access code. Only a change is sent, so nothing here may
 * change on its own (no clock).
 */
data class Glance(
    val bank: Int,
    val limit: Int,
    val curfew: Boolean,
    val released: Boolean,
    /** When the running Unlock ends, in seconds since 1970; null when none runs. */
    val unlockEndsAt: Long?,
    /** How long one Voucher unlocks for. */
    val unlockMinutes: Int,
    /** When Curfew ends, "06:00". */
    val curfewEnd: String,
    /** Vouchers earned today, and the Daily goal. */
    val goalDone: Int,
    val goalTarget: Int,
    val streak: Int,
    /** Every switched-on source, closest to its next Voucher first. */
    val sources: List<Source>,
) {
    /** One source and how far along it is to its next Voucher. */
    data class Source(
        val name: String,
        val color: Int,
        val kind: String,
        val progress: Double,
        val every: Int,
        val earned: Int,
    ) {
        /** How far along to the next Voucher, 0 to 1; 0 for a source that pays per item (Tasks, from a Ledger older than planned minutes). */
        val share: Double get() = if (every > 1) (progress / every).coerceIn(0.0, 1.0) else 0.0

        /** What's left to the next Voucher, in the source's own unit, as the app says it. */
        val left: String get() {
            val n = (every - progress).coerceAtLeast(0.0).let { Math.ceil(it).toInt() }
            return when (kind) {
                "tasks" -> "$n planned min"
                "steps" -> "${NumberFormat.getIntegerInstance(Locale.US).format(n)} steps"
                "workout" -> "$n zone min"
                else -> "$n min"
            }
        }
    }

    /** The Tile's rings: the three sources closest to their next Voucher, leaving out per-item ones. */
    val rings: List<Source> get() = sources.filter { it.every > 1 }.take(3)

    fun toJson(): JSONObject = JSONObject()
        .put("bank", bank)
        .put("limit", limit)
        .put("curfew", curfew)
        .put("released", released)
        .put("unlockEndsAt", unlockEndsAt ?: JSONObject.NULL)
        .put("unlockMinutes", unlockMinutes)
        .put("curfewEnd", curfewEnd)
        .put("goalDone", goalDone)
        .put("goalTarget", goalTarget)
        .put("streak", streak)
        .put("sources", JSONArray(sources.map {
            JSONObject().put("name", it.name).put("color", it.color).put("kind", it.kind)
                .put("progress", it.progress).put("every", it.every).put("earned", it.earned)
        }))

    companion object {
        /** Where the phone puts the Glance in the Wear OS data layer. */
        const val PATH = "/voucher/glance"
        const val KEY = "json"

        /** What the watch asks the phone for, and the phone's Wear OS capability that answers. */
        const val TEAR = "/voucher/tear"
        const val REASON = "/voucher/reason"
        const val PHONE = "voucher_phone"
        /** The phone's answer to TEAR when the Ledger Redeemed one. */
        const val TORN = "torn"

        /** The answers to "Why now?", as the phone's notification offers them. */
        val REASONS = listOf("Bored", "Avoiding a task", "Tired")

        /** The Bank's size when the Ledger doesn't say (the app's own fallback). */
        private const val DEFAULT_LIMIT = 24

        /** From the Ledger's `/status` answer. */
        fun of(status: JSONObject, unlockEndsAt: Long?, curfew: Boolean, released: Boolean): Glance {
            val settings = status.optJSONObject("settings") ?: JSONObject()
            val today = status.optJSONObject("today") ?: JSONObject()
            val list = today.optJSONArray("sources") ?: JSONArray()
            val sources = (0 until list.length()).map { list.getJSONObject(it) }
                .filter { it.optBoolean("on") && it.optInt("every") > 0 }
                .map { s ->
                    Source(
                        name = s.optString("name").ifEmpty { s.optString("id") },
                        color = VoucherColors.source(s),
                        kind = s.optString("kind"),
                        progress = s.optDouble("progress", 0.0),
                        every = s.optInt("every"),
                        earned = s.optInt("earned"),
                    )
                }
                // Closest first; a stable sort keeps the Ledger's order among equals.
                .sortedByDescending { it.share }
            val limit = settings.optInt("bank_limit")
            return Glance(
                bank = status.optInt("bank"),
                limit = if (limit > 0) limit else DEFAULT_LIMIT,
                curfew = curfew,
                released = released,
                unlockEndsAt = unlockEndsAt,
                unlockMinutes = settings.optInt("unlock_minutes"),
                curfewEnd = settings.optString("curfew_end").take(5).ifEmpty { "06:00" },
                goalDone = today.optInt("earned"),
                goalTarget = today.optInt("goal"),
                streak = today.optInt("streak"),
                sources = sources,
            )
        }

        fun fromJson(j: JSONObject): Glance {
            val list = j.optJSONArray("sources") ?: JSONArray()
            return Glance(
                bank = j.optInt("bank"),
                limit = j.optInt("limit", DEFAULT_LIMIT),
                curfew = j.optBoolean("curfew"),
                released = j.optBoolean("released"),
                unlockEndsAt = if (j.isNull("unlockEndsAt")) null else j.optLong("unlockEndsAt"),
                unlockMinutes = j.optInt("unlockMinutes"),
                curfewEnd = j.optString("curfewEnd", "06:00"),
                goalDone = j.optInt("goalDone"),
                goalTarget = j.optInt("goalTarget"),
                streak = j.optInt("streak"),
                sources = (0 until list.length()).map { list.getJSONObject(it) }.map {
                    Source(it.optString("name"), it.optInt("color"), it.optString("kind"),
                        it.optDouble("progress"), it.optInt("every"), it.optInt("earned"))
                },
            )
        }
    }
}
