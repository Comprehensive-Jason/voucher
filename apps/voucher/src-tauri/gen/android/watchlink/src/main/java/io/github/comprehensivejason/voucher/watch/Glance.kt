package io.github.comprehensivejason.voucher.watch

import io.github.comprehensivejason.voucher.VoucherColors
import org.json.JSONArray
import org.json.JSONObject
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.util.Locale

/**
 * What the watch shows, as the phone sends it: the Bank, the running Unlock,
 * Curfew, and Today (every switched-on source, the Daily goal, and the
 * Streak). The phone works it out from the Ledger's last answer and sends it
 * over Wear OS's own phone-to-watch link, so the watch never talks to the
 * Ledger and holds no access code. Only a change is sent, so nothing here may
 * change on its own (no clock): times are sent as moments, and the watch
 * compares them with its own clock.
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
    /**
     * When the running or next Curfew starts and ends, in seconds since 1970,
     * so the watch keeps time with the phone asleep. Null from a phone older
     * than these, when [curfew] is all there is.
     */
    val curfewStartsAt: Long? = null,
    val curfewEndsAt: Long? = null,
    /** The reason the running Unlock's last tear kept from the one before, until one is given. */
    val keptReason: String? = null,
    /** How many more a sick Day can tear; null when today isn't one, or from an older phone or Ledger. */
    val sickLeft: Int? = null,
) {
    /** Whether it's Curfew at [now] (seconds since 1970), by the watch's own clock when it can. */
    fun curfewAt(now: Long): Boolean =
        if (curfewStartsAt != null && curfewEndsAt != null) now in curfewStartsAt until curfewEndsAt else curfew

    /** How much of the running Curfew has passed at [now], 0 at its start up toward 1; 0 outside it, or when its times aren't known. */
    fun curfewDone(now: Long): Float =
        if (curfewStartsAt != null && curfewEndsAt != null && now in curfewStartsAt until curfewEndsAt)
            (now - curfewStartsAt).toFloat() / (curfewEndsAt - curfewStartsAt)
        else 0f

    /**
     * What tearing one at [now] would add, in minutes; 0 once an Unlock can't
     * run any longer. Past the Curfew it knows, the next one isn't known yet:
     * that's a whole Day away, so a full length.
     */
    fun tearMinutes(now: Long): Int = if (sickSpent(now)) 0 else tearMinutes(unlockMinutes, unlockEndsAt, curfewStartsAt.takeUnless { curfewEndsAt != null && now >= curfewEndsAt }, now)

    /** Whether today is a sick Day that has torn its most. It ends with the Curfew it knows, as the Day does. */
    fun sickSpent(now: Long): Boolean = sickLeft == 0 && (curfewEndsAt == null || now < curfewEndsAt)

    /** One source and how far along it is to its next Voucher. */
    data class Source(
        val name: String,
        val color: Int,
        val kind: String,
        val progress: Double,
        val every: Int,
        val earned: Int,
    ) {
        /** How far along to the next Voucher, 0 to 1; 0 for a source that pays per item (Tasks, from a Ledger older than task minutes). */
        val share: Double get() = if (every > 1) (progress / every).coerceIn(0.0, 1.0) else 0.0

        /** What's left to the next Voucher, in the source's own unit, as the app says it. */
        val left: String get() {
            val n = (every - progress).coerceAtLeast(0.0).let { Math.ceil(it).toInt() }
            return when (kind) {
                "tasks" -> "$n task min"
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
        .apply { if (curfewStartsAt != null && curfewEndsAt != null) put("curfewStartsAt", curfewStartsAt).put("curfewEndsAt", curfewEndsAt) }
        .apply { if (keptReason != null) put("keptReason", keptReason) }
        .apply { if (sickLeft != null) put("sickLeft", sickLeft) }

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

        /** The answers to "Why now?" (REASONS in notes.svelte.ts), row by row; the watch scrolls to the last. */
        private val REASON_ROWS = listOf(listOf("Bored", "Tired"), listOf("Avoiding a task"), listOf("Waiting", "Anxious"), listOf("Urgent", "Habit"))
        val REASONS = REASON_ROWS.flatten()

        /** The rows as the watch shows them: the last one first when it holds the [kept] reason, so that one never needs a scroll. */
        fun reasonRows(kept: String?): List<List<String>> =
            if (REASON_ROWS.last().any { it.lowercase() == kept }) listOf(REASON_ROWS.last()) + REASON_ROWS.dropLast(1) else REASON_ROWS

        /**
         * What's asked after an Unlock. [kept] is the reason a tear that
         * carries on an Unlock keeps unless another is tapped (whyQuestion in
         * notes.svelte.ts asks the same).
         */
        fun question(kept: String?): String = when (kept) {
            null -> "Why now?"
            "habit" -> "Still out of habit?"
            else -> "Still $kept?"
        }

        /** The kept reason in the Ledger's `/status` answer; null for none, or from an older Ledger. */
        fun keptReason(status: JSONObject?): String? =
            status?.optJSONObject("unlock")?.optString("kept_reason")?.ifEmpty { null }

        /** What a sick Day can still tear, in the Ledger's `/status` answer; null when today isn't one, or from an older Ledger. */
        fun sickLeft(status: JSONObject?): Int? =
            status?.takeIf { it.has("sick_left") && !it.isNull("sick_left") }?.optInt("sick_left")

        /** The Bank's size when the Ledger doesn't say (the app's own fallback). */
        private const val DEFAULT_LIMIT = 24

        /**
         * What tearing one Voucher at [now] (seconds since 1970) adds, in whole
         * minutes: its full length, or what's left before Curfew if that's
         * less, counted from the end of an Unlock that's running. The Ledger
         * cuts it the same way (`room_before_curfew`). 0 means it would be refused.
         */
        fun tearMinutes(unlockMinutes: Int, unlockEndsAt: Long?, curfewStartsAt: Long?, now: Long): Int {
            if (curfewStartsAt == null) return unlockMinutes
            val room = (curfewStartsAt - maxOf(now, unlockEndsAt ?: 0)) / 60
            return room.coerceIn(0, unlockMinutes.toLong()).toInt()
        }

        /**
         * The running Curfew at [now] (seconds since 1970), or the next one,
         * from Rules' start and end in the Ledger's time zone, as the phone
         * works Curfew out; null when start and end are the same (no Curfew).
         */
        fun curfewAround(settings: JSONObject, now: Long): Pair<Long, Long>? {
            fun time(key: String, fallback: String) =
                runCatching { LocalTime.parse(settings.optString(key).take(5)) }.getOrElse { LocalTime.parse(fallback) }
            val start = time("curfew_start", "22:00")
            val end = time("curfew_end", "06:00")
            if (start == end) return null
            val zone = runCatching { ZoneId.of(settings.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
            val local = Instant.ofEpochSecond(now).atZone(zone)
            // The last start at or before now, and the end after it.
            var date = local.toLocalDate().let { if (it.atTime(start).atZone(zone) > local) it.minusDays(1) else it }
            fun window(d: LocalDate): Pair<Long, Long> {
                val from = d.atTime(start).atZone(zone)
                val to = (if (end > start) d else d.plusDays(1)).atTime(end).atZone(zone)
                return from.toEpochSecond() to to.toEpochSecond()
            }
            if (window(date).second <= now) date = date.plusDays(1)
            return window(date)
        }

        /** From the Ledger's `/status` answer; with [now], the Glance carries Curfew's clock too. */
        fun of(status: JSONObject, unlockEndsAt: Long?, curfew: Boolean, released: Boolean, now: Long? = null): Glance {
            val settings = status.optJSONObject("settings") ?: JSONObject()
            val window = now?.let { curfewAround(settings, it) }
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
                curfewStartsAt = window?.first,
                curfewEndsAt = window?.second,
                keptReason = if (unlockEndsAt != null) keptReason(status) else null,
                sickLeft = sickLeft(status),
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
                curfewStartsAt = if (j.has("curfewStartsAt")) j.optLong("curfewStartsAt") else null,
                curfewEndsAt = if (j.has("curfewEndsAt")) j.optLong("curfewEndsAt") else null,
                keptReason = j.optString("keptReason").ifEmpty { null },
                sickLeft = if (j.has("sickLeft")) j.optInt("sickLeft") else null,
            )
        }
    }
}
