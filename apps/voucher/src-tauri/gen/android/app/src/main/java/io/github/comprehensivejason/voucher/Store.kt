package io.github.comprehensivejason.voucher

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Which Ledger this device uses: written by the app's Rust side during setup. */
data class Connection(val url: String, val key: String, val code: String? = null)

/**
 * What the Android side remembers between runs: the Ledger connection, the
 * Ledger's last answer (so blocking keeps working offline), counts of blocked
 * opens, the last minutes reported per source, and the browsers' host changes.
 */
object Store {
    private fun prefs(ctx: Context): SharedPreferences =
        ctx.getSharedPreferences("voucher", Context.MODE_PRIVATE)

    /** Tauri's app_data_dir on Android is the app's data folder itself (checked on a device). */
    fun connection(ctx: Context): Connection? {
        val file = File(ctx.dataDir, "ledger.json")
        return try {
            val json = JSONObject(file.readText())
            Connection(json.getString("url").trimEnd('/'), json.getString("key"), json.optString("code").ifEmpty { null })
        } catch (e: Exception) {
            null
        }
    }

    /** A stable name for this device, shown in Rules and used to release it. */
    fun deviceId(ctx: Context): String {
        val p = prefs(ctx)
        p.getString("device_id", null)?.let { return it }
        val id = "${Build.MODEL}-${(0..0xffff).random().toString(16).padStart(4, '0')}"
            .replace(Regex("[^A-Za-z0-9-]"), "")
        p.edit().putString("device_id", id).apply()
        return id
    }

    fun saveStatus(ctx: Context, status: JSONObject) {
        prefs(ctx).edit().putString("status", status.toString()).apply()
    }

    fun lastStatus(ctx: Context): JSONObject? =
        prefs(ctx).getString("status", null)?.let { runCatching { JSONObject(it) }.getOrNull() }

    /** Packages this device has suspended, so they can be released when removed from every blocklist. */
    fun suspended(ctx: Context): Set<String> = prefs(ctx).getStringSet("suspended", emptySet())!!.toSet()
    fun setSuspended(ctx: Context, packages: Set<String>) =
        prefs(ctx).edit().putStringSet("suspended", packages).apply()

    // Blocked opens, counted per app per Day by the accessibility service.
    fun attempts(ctx: Context, day: String): Map<String, Int> {
        val json = prefs(ctx).getString("attempts_$day", null) ?: return emptyMap()
        val obj = JSONObject(json)
        return obj.keys().asSequence().associateWith { obj.getInt(it) }
    }

    fun countAttempt(ctx: Context, day: String, pkg: String) {
        val counts = attempts(ctx, day).toMutableMap()
        counts[pkg] = (counts[pkg] ?: 0) + 1
        prefs(ctx).edit().putString("attempts_$day", JSONObject(counts as Map<*, *>).toString()).apply()
    }

    fun closedWithoutTearing(ctx: Context, day: String): Int = prefs(ctx).getInt("closed_$day", 0)
    fun countClosed(ctx: Context, day: String) =
        prefs(ctx).edit().putInt("closed_$day", closedWithoutTearing(ctx, day) + 1).apply()

    /** The last running total of minutes sent to the Ledger, per source and Day. */
    fun reported(ctx: Context, source: String, day: String): Int = prefs(ctx).getInt("reported_${source}_$day", -1)
    fun setReported(ctx: Context, source: String, day: String, minutes: Int) =
        prefs(ctx).edit().putInt("reported_${source}_$day", minutes).apply()

    /** The Ledger's settings and blocked lists as last seen on `day`, so the
     *  totals sent after it ends count by its rules, not the next Day's. */
    fun dayRules(ctx: Context, day: String): JSONObject? =
        prefs(ctx).getString("rules_$day", null)?.let { runCatching { JSONObject(it) }.getOrNull() }

    /** Keeps `status`'s rules for `day`, and only that Day's and the one before. */
    fun setDayRules(ctx: Context, day: String, status: JSONObject) {
        val rules = JSONObject().put("settings", status.optJSONObject("settings"))
            .put("blocked", status.optJSONObject("blocked")).toString()
        val p = prefs(ctx)
        val keep = setOf("rules_$day", "rules_${java.time.LocalDate.parse(day).minusDays(1)}")
        val stale = p.all.keys.filter { it.startsWith("rules_") && it !in keep }
        if (p.getString("rules_$day", null) == rules && stale.isEmpty()) return
        p.edit().apply { stale.forEach(::remove) }.putString("rules_$day", rules).apply()
    }

    /** Lasting yes/no markers, such as a Day whose usage was sent for the last time. */
    fun flag(ctx: Context, key: String): Boolean = prefs(ctx).getBoolean("flag_$key", false)
    fun setFlag(ctx: Context, key: String) = prefs(ctx).edit().putBoolean("flag_$key", true).apply()

    /** The Distraction minutes last sent for a Day, so unchanged ones aren't sent again. */
    fun usageSent(ctx: Context, day: String): String? = prefs(ctx).getString("usage_sent_$day", null)
    fun setUsageSent(ctx: Context, day: String, sent: String) = prefs(ctx).edit().putString("usage_sent_$day", sent).apply()

    /** The last of something sent to the Ledger (sleep, calendar), so unchanged data isn't sent again. */
    fun sent(ctx: Context, what: String): String? = prefs(ctx).getString("sent_$what", null)
    fun setSent(ctx: Context, what: String, sent: String) = prefs(ctx).edit().putString("sent_$what", sent).apply()

    /**
     * Each browser's host changes, oldest first, for site time (see Sites).
     * Stored as {"com.android.chrome": [[millis, "youtube.com"], [millis, ""]]},
     * where "" is no site.
     */
    @Synchronized
    fun siteMarks(ctx: Context): Map<String, List<Sites.Mark>> {
        val json = prefs(ctx).getString("site_marks", null) ?: return emptyMap()
        val obj = runCatching { JSONObject(json) }.getOrNull() ?: return emptyMap()
        return obj.keys().asSequence().associateWith { pkg ->
            val arr = obj.getJSONArray(pkg)
            (0 until arr.length()).map { i ->
                val m = arr.getJSONArray(i)
                Sites.Mark(m.getLong(0), m.getString(1).ifEmpty { null })
            }
        }
    }

    /**
     * Logs that `pkg` showed `host` from `at` on, unless it already did. Marks
     * older than two Days go, but each browser keeps its last older one,
     * which says what it showed at the start of what is kept.
     */
    @Synchronized
    fun addSiteMark(ctx: Context, pkg: String, at: Long, host: String?) {
        val all = siteMarks(ctx).toMutableMap()
        val marks = all[pkg].orEmpty()
        if (marks.isEmpty() && host == null) return
        if (marks.lastOrNull()?.host == host) return
        val cutoff = at - 50 * 3_600_000L
        val keepFrom = (marks.indexOfLast { it.at < cutoff }).coerceAtLeast(0)
        all[pkg] = marks.drop(keepFrom) + Sites.Mark(at, host)
        val obj = JSONObject()
        for ((p, ms) in all) obj.put(p, JSONArray(ms.map { JSONArray().put(it.at).put(it.host ?: "") }))
        prefs(ctx).edit().putString("site_marks", obj.toString()).apply()
    }

    /** The apps to block right now, for the Accessibility service (set by the Enforcer). */
    fun blockedApps(ctx: Context): Set<String> = prefs(ctx).getStringSet("blocked_apps", emptySet())!!.toSet()
    fun setBlockedApps(ctx: Context, packages: Set<String>) =
        prefs(ctx).edit().putStringSet("blocked_apps", packages).apply()

    /**
     * Whether Voucher's own settings pages are guarded: once the Ledger's Setup
     * is done (the Enforcer sets that) and this device is armed, until it is
     * released.
     */
    fun guarded(ctx: Context): Boolean = prefs(ctx).getBoolean("guarded", false) && armed(ctx)
    fun setGuarded(ctx: Context, on: Boolean) = prefs(ctx).edit().putBoolean("guarded", on).apply()

    /**
     * Whether Voucher has seen all four of its permissions on, from its own
     * screens. The Ledger's Setup can be done on another device, so without
     * this a new phone would be sent home from its own Accessibility page the
     * moment the switch went on.
     */
    fun armed(ctx: Context): Boolean = prefs(ctx).getBoolean("armed", false)
    fun setArmed(ctx: Context, on: Boolean) = prefs(ctx).edit().putBoolean("armed", on).apply()

    /** Sites the browsers are blocking right now, so a blocked page's address isn't taken for a visit. */
    fun enforcedSites(ctx: Context): Set<String> = prefs(ctx).getStringSet("enforced_sites", emptySet())!!.toSet()
    /** The Allowed sites kept open inside them (music.youtube.com inside youtube.com). */
    fun allowedSites(ctx: Context): Set<String> = prefs(ctx).getStringSet("allowed_sites", emptySet())!!.toSet()
    fun setEnforcedSites(ctx: Context, sites: Set<String>, allowed: Set<String> = emptySet()) =
        prefs(ctx).edit().putStringSet("enforced_sites", sites).putStringSet("allowed_sites", allowed).apply()

    /**
     * Forgets every value kept for a Day before `oldest` (reported totals,
     * attempts, sent markers, and the like), so the file holding them stops
     * growing a little every Day.
     */
    fun forgetDaysBefore(ctx: Context, oldest: java.time.LocalDate) {
        val p = prefs(ctx)
        val old = p.all.keys.filter { key ->
            // The last date in the key is its Day; a source id could hold one too.
            DATE.findAll(key).lastOrNull()?.value?.let { runCatching { java.time.LocalDate.parse(it) }.getOrNull() }?.isBefore(oldest) == true
        }
        if (old.isEmpty()) return
        p.edit().apply { old.forEach(::remove) }.apply()
    }
    private val DATE = Regex("""\d{4}-\d{2}-\d{2}""")

    /** The Day whose Curfew question is in a notification still waiting for an answer. */
    fun askedDay(ctx: Context): String? = prefs(ctx).getString("asked_day", null)
    fun setAskedDay(ctx: Context, day: String?) = prefs(ctx).edit().putString("asked_day", day).apply()

    /** The "Why now?" answers the Ledger last listed, oldest first (see [WhyNow.top]). */
    fun reasonsGiven(ctx: Context): List<String> {
        val arr = runCatching { JSONArray(prefs(ctx).getString("reasons_given", "[]")) }.getOrNull() ?: return emptyList()
        return (0 until arr.length()).map { arr.getString(it) }
    }
    fun setReasonsGiven(ctx: Context, given: List<String>) =
        prefs(ctx).edit().putString("reasons_given", JSONArray(given).toString()).apply()

    /** Whether the last moment notification sent was "Bank full". */
    fun fullShown(ctx: Context): Boolean = prefs(ctx).getBoolean("full_shown", false)
    fun setFullShown(ctx: Context, shown: Boolean) = prefs(ctx).edit().putBoolean("full_shown", shown).apply()

    /** One-shot markers, such as which moment notifications were already sent. */
    fun once(ctx: Context, key: String): Boolean {
        val p = prefs(ctx)
        if (p.getBoolean("once_$key", false)) return false
        p.edit().putBoolean("once_$key", true).apply()
        return true
    }

    /** Markers whose check is under way in this process, held in memory only. */
    private val checking = mutableSetOf<String>()

    /**
     * Like [once], for a marker spent only once its check has read what it
     * needs ([checked]); until then it's held in memory ([unchecked] gives it
     * back). A check that fails, or a process killed mid-check, leaves it
     * unspent, so it's tried again.
     */
    // One lock for the read, the hold, and the spend, so a check can't start
    // between a finished one's spend and its release.
    fun checking(ctx: Context, key: String): Boolean = synchronized(checking) {
        !prefs(ctx).getBoolean("once_$key", false) && checking.add(key)
    }
    fun checked(ctx: Context, key: String) = synchronized(checking) {
        prefs(ctx).edit().putBoolean("once_$key", true).apply()
        checking.remove(key)
    }
    fun unchecked(key: String) = synchronized(checking) { checking.remove(key) }

    /**
     * A route the blocked-app screen asked the interface to show, or [LEFT]:
     * the person left Voucher or opened it themselves, so a blocked or
     * locked screen it was showing gives way to Today.
     */
    const val LEFT = "left"
    fun setPendingRoute(ctx: Context, route: String?) = prefs(ctx).edit().putString("route", route).apply()
    fun takePendingRoute(ctx: Context): String? {
        val route = prefs(ctx).getString("route", null)
        setPendingRoute(ctx, null)
        return route
    }

    /** The stretches someone was at the phone (see [Presence]), oldest first, from the last two Days. */
    fun presence(ctx: Context): List<Presence.Window> = windows(ctx, "presence")

    fun setPresence(ctx: Context, windows: List<Presence.Window>) = setWindows(ctx, "presence", windows)

    /** The stretches of inputs close together (see [Presence.TOUCH_MS]), oldest first, from the last two Days. */
    fun touches(ctx: Context): List<Presence.Window> = windows(ctx, "touches")

    fun setTouches(ctx: Context, windows: List<Presence.Window>) = setWindows(ctx, "touches", windows)

    /** When the accessibility service first noted inputs on this device, or null if it never has. */
    fun presenceSince(ctx: Context): Long? = prefs(ctx).getLong("presence_since", -1).takeIf { it >= 0 }

    fun setPresenceSince(ctx: Context, at: Long) = prefs(ctx).edit().putLong("presence_since", at).apply()

    /** The stretches the phone was playing sound (see [Listening]), oldest first, from the last two Days. */
    fun sound(ctx: Context): List<Presence.Window> = windows(ctx, "sound")

    fun setSound(ctx: Context, windows: List<Presence.Window>) = setWindows(ctx, "sound", windows)

    /** How long stretches of presence, touches, and sound are kept: two Days and a bit. */
    const val WINDOWS_KEPT_MS = 50 * 3_600_000L

    private fun windows(ctx: Context, key: String): List<Presence.Window> {
        val arr = runCatching { JSONArray(prefs(ctx).getString(key, "[]")) }.getOrNull() ?: return emptyList()
        return (0 until arr.length()).map { i -> arr.getJSONArray(i).let { Presence.Window(it.getLong(0), it.getLong(1)) } }
    }

    private fun setWindows(ctx: Context, key: String, windows: List<Presence.Window>) {
        val cutoff = System.currentTimeMillis() - WINDOWS_KEPT_MS
        val arr = JSONArray(windows.filter { it.to >= cutoff }.map { JSONArray().put(it.from).put(it.to) })
        prefs(ctx).edit().putString(key, arr.toString()).apply()
    }
}
