package io.github.comprehensivejason.voucher

import android.app.admin.DevicePolicyManager
import android.app.usage.UsageEvents
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import io.github.comprehensivejason.voucher.watch.Glance
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.util.concurrent.Executor
import java.util.concurrent.Executors

/** What one pass of the Enforcer decided, for the notification, tile, and widgets. */
data class Decision(
    val status: JSONObject?,
    val unlockEndsAt: Long?,
    val curfew: Boolean,
    val released: Boolean,
    val day: String,
    val curfewEnd: String,
) {
    val bank: Int get() = status?.optInt("bank") ?: 0
    val bankLimit: Int get() = status?.optJSONObject("settings")?.optInt("bank_limit") ?: 0
    val unlockMinutes: Int get() = status?.optJSONObject("settings")?.optInt("unlock_minutes") ?: 10
    /** What tearing one at [now] (seconds since 1970) would add; see [Glance.tearMinutes]. */
    fun tearMinutes(now: Long): Int = Glance.tearMinutes(
        unlockMinutes, unlockEndsAt, status?.optJSONObject("settings")?.let { Glance.curfewAround(it, now) }?.first, now)
    val earned: Int get() = status?.optJSONObject("today")?.optInt("earned") ?: 0
    val goal: Int get() = status?.optJSONObject("today")?.optInt("goal") ?: 0
    val streak: Int get() = status?.optJSONObject("today")?.optInt("streak") ?: 0
    val unlocked: Boolean get() = released || (unlockEndsAt != null && !curfew)
}

/** Cuts [start, end) (opened at the third argument) into the parts that count, calling the last argument for each. */
private typealias Clip = (Long, Long, Long, (Long, Long) -> Unit) -> Unit

/**
 * One pass of the rules on this device. Distractions are blocked unless a
 * genuine Unlock is running outside Curfew: this works out what to block, and
 * the Accessibility service blocks it (ADR 0012). The Ledger's last answer is
 * kept, so losing the network never unblocks anything: a cached Unlock still
 * runs out on time, and Curfew is worked out from [TrustedClock].
 */
object Enforcer {
    private const val TAG = "VoucherEnforcer"

    fun admin(ctx: Context) = ComponentName(ctx, VoucherAdminReceiver::class.java)
    fun dpm(ctx: Context): DevicePolicyManager = ctx.getSystemService(DevicePolicyManager::class.java)
    fun isOwner(ctx: Context) = dpm(ctx).isDeviceOwnerApp(ctx.packageName)

    /** Held while the Ledger is asked and its answer applied: one request, so never long. */
    private val applying = Any()
    /** Held while a pass reports to the Ledger, which takes several requests and reads. */
    private val reporting = Any()

    /** How often a pass reports everything, and checks in (the Ledger calls 10 minutes of silence a Gap). */
    private const val REPORT_MS = 2 * 60_000L
    /** How many Days back what a Day reported is kept on the phone. */
    private const val KEPT_DAYS = 14L
    /** The Day whose older values were last forgotten. */
    private var forgotten: String? = null
    /** How long into a Day yesterday's totals are still sent. */
    private const val SETTLING_MS = 12 * 60 * 60_000L
    /** How many Days back [reportApps] sends: Android keeps about ten, less today and the one its log starts in. */
    private const val APP_DAYS = 8L
    /** When one last did, by [SystemClock.elapsedRealtime]; null for not yet. */
    private var reportedAt: Long? = null
    /** When yesterday's totals were last sent, on the same clock as `reportedAt`. */
    private var settledAt: Long? = null
    private const val SETTLE_MS = 15 * 60_000L
    /** Milliseconds from the last pass until a Focused time source has another whole minute; null if none is growing. */
    @Volatile var untilMinute: Long? = null
        private set

    /**
     * The Ledger's last answer, whom it came from, when, and when [follow]
     * last heard that nothing had changed since, by [SystemClock.elapsedRealtime].
     */
    private class Heard(val status: JSONObject, val from: Connection, val at: Long, val still: Long = at) {
        /** Whether it can stand in for asking. Not for long even so: the Day can turn with nothing else changing. */
        fun fresh(now: Long) = now - still < HEARD_MS && now - at < REPORT_MS
    }
    @Volatile private var heard: Heard? = null
    /** Longer than the Ledger holds an answer back. */
    private const val HEARD_MS = 30_000L

    /**
     * A pass: [apply] the Ledger's answer, report this Day's numbers when
     * that's due (or if [everything] is asked for) and its Focused time
     * whenever it could be growing, and post any notifications due. The halves lock apart, so a tear applied with
     * [apply] never waits behind a pass's reporting.
     */
    fun tick(ctx: Context, everything: Boolean = true): Decision {
        val (decision, connection, fresh) = apply(ctx, ask = everything)
        val status = decision.status
        val day = decision.day
        val settings = status?.optJSONObject("settings")
        val zone = runCatching { ZoneId.of(settings?.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
        val end = time(settings?.optString("curfew_end"), "06:00")
        synchronized(reporting) {
            val now = SystemClock.elapsedRealtime()
            val due = everything || reportedAt?.let { now - it >= REPORT_MS } ?: true
            untilMinute = null
            // For the first hours of a Day, yesterday's last totals are sent too: minutes
            // not yet sent when it ended (offline overnight, a workout synced late) still count.
            val yesterday = LocalDate.parse(day).minusDays(1).toString()
            val dayStart = LocalDate.parse(day).atTime(end).atZone(zone).toInstant().toEpochMilli()
            // Yesterday's totals count by the rules it ended with, where the phone saw them.
            // Only a fresh answer, filed under the Day the Ledger judged it for.
            if (status != null && fresh) Store.setDayRules(ctx, status.optJSONObject("today")?.optString("day")?.ifEmpty { null } ?: day, status)
            val before = Store.dayRules(ctx, yesterday) ?: status
            val beforeSettings = before?.optJSONObject("settings")
            val beforeZone = runCatching { ZoneId.of(beforeSettings?.optString("time_zone")) }.getOrElse { zone }
            val beforeEnd = time(beforeSettings?.optString("curfew_end"), "06:00")
            // Yesterday's totals settle within minutes, so they are sent on a slower beat.
            val settling = TrustedClock.nowMillis(ctx) - dayStart < SETTLING_MS &&
                (everything || settledAt?.let { now - it >= SETTLE_MS } ?: true)
            if (connection != null && status != null && fresh && (due || focusing(ctx, status))) {
                UsageLog.shared(ctx, minOf(sharedFrom(day, zone, end), sharedFrom(day, beforeZone, beforeEnd))) {
                    reportFocus(ctx, connection, status, zone, end, day)
                    if (due && settling && before != null) reportFocus(ctx, connection, before, beforeZone, beforeEnd, yesterday, until = dayStart)
                    if (due) reportUsage(ctx, connection, status, zone, end, day, before ?: status, beforeZone, beforeEnd)
                    if (due) reportApps(ctx, connection, zone, end, day)
                }
            }
            if (day != forgotten) {
                Store.forgetDaysBefore(ctx, LocalDate.parse(day).minusDays(KEPT_DAYS))
                forgotten = day
            }
            if (connection != null && status != null && fresh && due) {
                reportHealth(ctx, connection, status, zone, end, day)
                if (settling && before != null) reportHealth(ctx, connection, before, beforeZone, beforeEnd, yesterday, until = dayStart)
                reportSleep(ctx, connection, day)
                Calendars.report(ctx, connection, status, zone, end, day)
                Plans.report(ctx, connection, status)
                // Silences between check-ins show in the Log as Gaps, so a device whose
                // blocking was switched off stops checking in.
                if (decision.released || Permissions.blocking(ctx)) runCatching { LedgerClient.post(connection, "/check-in?device=${android.net.Uri.encode(Store.deviceId(ctx))}") }
                if (settling) settledAt = now
                reportedAt = now
            }
            Moments.check(ctx, decision)
            Plans.check(ctx, status ?: Store.lastStatus(ctx))
            Questions.check(ctx, decision)
            Verdicts.check(ctx, decision)
        }
        return decision
    }

    /** What [apply] did: its decision, and whether the status under it is the Ledger's answer just now. */
    data class Applied(val decision: Decision, val connection: Connection?, val fresh: Boolean)

    /**
     * Asks the Ledger for its status and applies it at once: what the
     * Accessibility service blocks, and the notification, tile, widgets,
     * and watch. With no answer, the last one is applied again. Unless told
     * to [ask], an answer [follow] got just now will do.
     */
    fun apply(ctx: Context, ask: Boolean = true): Applied = synchronized(applying) {
        val connection = Store.connection(ctx)
        val known = heard?.takeIf { !ask && it.from == connection && it.fresh(SystemClock.elapsedRealtime()) }?.status
        val fresh = known ?: connection?.let { runCatching { LedgerClient.get(it, "/status") }.getOrNull() }
        if (known == null) hear(ctx, connection, fresh)
        show(ctx, connection, fresh)
    }

    /** Keeps an answer from the Ledger (null for none). Called with [applying] held. */
    private fun hear(ctx: Context, from: Connection?, status: JSONObject?) {
        heard = if (from == null || status == null) null else Heard(status, from, SystemClock.elapsedRealtime())
        status?.let { Store.saveStatus(ctx, it) }
    }

    /**
     * Waits for the Ledger's status to change and applies it the moment it
     * does: it holds the request open until then, or for 25 seconds. False,
     * at once, if there is nothing to wait on: no answer yet for a pass to
     * have found, or an older Ledger, which can't say when it changes.
     */
    fun follow(ctx: Context): Boolean {
        val last = heard?.takeIf { it.from == Store.connection(ctx) } ?: return false
        val seen = last.status.optString("revision").ifEmpty { return false }
        val status = try {
            LedgerClient.nextStatus(last.from, seen)
        } catch (e: Exception) {
            // The next pass asks plainly, and finds out whether it's reachable.
            synchronized(applying) { if (heard === last) heard = null }
            return false
        }
        synchronized(applying) {
            // Asked plainly meanwhile, after a tear or a long sleep, say: that answer may be newer, so wait on from it.
            if (heard !== last || Store.connection(ctx) != last.from) return true
            if (status == null) {
                heard = Heard(last.status, last.from, last.at, SystemClock.elapsedRealtime())
            } else {
                hear(ctx, last.from, status)
                show(ctx, last.from, status)
            }
        }
        return true
    }

    /** Applies the Ledger's answer, or the last one if [fresh] is null. Called with [applying] held. */
    private fun show(ctx: Context, connection: Connection?, fresh: JSONObject?): Applied {
        val decision = decide(ctx, fresh ?: Store.lastStatus(ctx), connection)
        // Device Owner is no longer used (ADR 0012); a device set up with it is let go once.
        if (isOwner(ctx)) leaveDeviceOwner(ctx)
        if (decision.released) letGo(ctx) else block(ctx, decision)
        VoucherAccessibilityService.recheck()
        Surfaces.refresh(ctx, decision)
        Moments.clearFull(ctx, decision)
        fresh?.let {
            Questions.clearAnswered(ctx, it)
            Verdicts.clearEnded(ctx, it)
        }
        return Applied(decision, connection, fresh != null)
    }

    /**
     * What a status means at the trusted time now: Curfew, the Day, a running
     * Unlock, and whether this device is released. Unlike [tick] it contacts
     * no one, blocks nothing, and reports nothing, so a widget can be drawn
     * from the saved status before a pass has run.
     */
    fun decide(ctx: Context, status: JSONObject?, connection: Connection?): Decision {
        val now = TrustedClock.nowSeconds(ctx)
        val settings = status?.optJSONObject("settings")
        val zone = runCatching { ZoneId.of(settings?.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
        val start = time(settings?.optString("curfew_start"), "22:00")
        val end = time(settings?.optString("curfew_end"), "06:00")
        val local = Instant.ofEpochSecond(now).atZone(zone)
        val curfew = inWindow(local.toLocalTime(), start, end)
        val day = (if (local.toLocalTime() < end) local.toLocalDate().minusDays(1) else local.toLocalDate()).toString()
        val wire = status?.optJSONObject("unlock")?.optString("wire")
        val unlockEndsAt = if (connection != null && !wire.isNullOrEmpty()) LedgerClient.verifyUnlock(wire, connection.key, now) else null
        val released = settings?.optJSONArray("released_devices")?.let { arr ->
            (0 until arr.length()).any { arr.getString(it) == Store.deviceId(ctx) }
        } ?: false
        return Decision(status, unlockEndsAt, curfew, released, day, end.toString())
    }

    private fun time(text: String?, fallback: String): LocalTime =
        runCatching { LocalTime.parse(text!!.take(5)) }.getOrElse { LocalTime.parse(fallback) }

    /** Curfew usually crosses midnight, so it is "after the start or before the end". */
    private fun inWindow(t: LocalTime, start: LocalTime, end: LocalTime) =
        if (start <= end) t >= start && t < end else t >= start || t < end

    private fun strings(arr: JSONArray?): List<String> = arr?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList()

    /** The blocked domains in a status, without maintained lists' names, and the Allowed sites inside them. */
    private class SiteRules(status: JSONObject?) {
        private val blocked = status?.optJSONObject("blocked")
        val sites = strings(blocked?.optJSONArray("sites")).filterNot { it.startsWith("list:") }
        val allowed = strings(blocked?.optJSONArray("allowed_sites")).filterNot { it.startsWith("list:") || it in sites }
        fun blocking(host: String) = Sites.blocking(host, sites, allowed)
    }

    /** [blockedPackages]' last answer: right until the blocklists, or the apps installed (Android's count of changes to them), change. */
    private class Blocked(val entries: List<String>, val changes: Int, val packages: Set<String>)
    @Volatile private var blocked: Blocked? = null

    /**
     * The installed packages the blocklists cover. "category:game" stands for
     * every app Android marks as a game.
     */
    fun blockedPackages(ctx: Context, status: JSONObject?): Set<String> {
        val entries = strings(status?.optJSONObject("blocked")?.optJSONArray("apps"))
        blocked?.let { if (it.entries == entries && ctx.packageManager.getChangedPackages(it.changes) == null) return it.packages }
        // Counted before looking, so an app installed meanwhile is looked for again.
        val changes = ctx.packageManager.getChangedPackages(0)?.sequenceNumber ?: 0
        return findBlocked(ctx, entries).also { blocked = Blocked(entries, changes, it) }
    }

    private fun findBlocked(ctx: Context, entries: List<String>): Set<String> {
        val out = entries.filter { !it.startsWith("category:") && installed(ctx, it) }.toMutableSet()
        if ("category:game" in entries) {
            val pm = ctx.packageManager
            pm.getInstalledApplications(PackageManager.ApplicationInfoFlags.of(0))
                .filter { it.category == ApplicationInfo.CATEGORY_GAME }
                .forEach { out.add(it.packageName) }
        }
        out.remove(ctx.packageName)
        return out
    }

    private fun installed(ctx: Context, pkg: String) =
        runCatching { ctx.packageManager.getApplicationInfo(pkg, 0); true }.getOrDefault(false)

    /**
     * Hands the Accessibility service what to block now: the apps and sites
     * the blocklists cover, outside an Unlock, and whether to guard Voucher's
     * own settings pages (once Setup is done, until the device is released).
     */
    private fun block(ctx: Context, d: Decision) {
        val block = !d.unlocked
        val rules = SiteRules(d.status)
        Store.setBlockedApps(ctx, if (block) blockedPackages(ctx, d.status) else emptySet())
        if (block) Store.setEnforcedSites(ctx, rules.sites.toSet(), rules.allowed.toSet()) else Store.setEnforcedSites(ctx, emptySet())
        Store.setGuarded(ctx, d.status?.optBoolean("setup_complete") == true)
    }

    /** This device was released: block nothing, stop guarding, and stop being a device admin, so Voucher can be uninstalled. */
    private fun letGo(ctx: Context) {
        Store.setBlockedApps(ctx, emptySet())
        Store.setEnforcedSites(ctx, emptySet())
        Store.setGuarded(ctx, false)
        Store.setArmed(ctx, false)
        val admin = admin(ctx)
        if (dpm(ctx).isAdminActive(admin)) runCatching { dpm(ctx).removeActiveAdmin(admin) }
    }

    /**
     * Lifts what Device Owner left behind and gives it up: suspensions outlive
     * the admin that set them, so they go first.
     */
    private fun leaveDeviceOwner(ctx: Context) {
        val dpm = dpm(ctx)
        val admin = admin(ctx)
        val suspended = Store.suspended(ctx)
        if (suspended.isNotEmpty()) runCatching { dpm.setPackagesSuspended(admin, suspended.toTypedArray(), false) }
        Store.setSuspended(ctx, emptySet())
        for (browser in BROWSERS) runCatching { dpm.setApplicationRestrictions(admin, browser, Bundle()) }
        runCatching { dpm.setUserControlDisabledPackages(admin, emptyList()) }
        runCatching { dpm.setShortSupportMessage(admin, null) }
        Log.i(TAG, "leaving Device Owner")
        runCatching { dpm.clearDeviceOwnerApp(ctx.packageName) }
    }

    /** Sends Workout zone minutes and Steps so far on `day` (until `until`, for a Day already over), when they have grown. */
    private fun reportHealth(ctx: Context, c: Connection, status: JSONObject, zone: ZoneId, end: LocalTime, day: String, until: Long? = null) {
        val sources = status.optJSONObject("settings")?.optJSONObject("sources") ?: return
        val dayStart = LocalDate.parse(day).atTime(end).atZone(zone).toInstant().toEpochMilli()
        val to = until?.let { Instant.ofEpochMilli(it) } ?: Instant.now()
        val workout = sources.optJSONObject("workout")
        if (workout != null && workout.optBoolean("on")) {
            // A Ledger from before the Workout heart rate has only a maximum: its 77% line.
            val rate = workout.optInt("workout_heart_rate").takeIf { it > 0 }
                ?: workout.optInt("max_heart_rate").takeIf { it > 0 }?.let { (it * 77 + 50) / 100 }
                ?: DEFAULT_WORKOUT_HEART_RATE
            Health.since(ctx, java.time.Instant.ofEpochMilli(dayStart), rate, to)?.let { w ->
                if (w.zoneMinutes > Store.reported(ctx, "workout", day)) {
                    val body = JSONObject().put("source", "workout").put("day", day).put("minutes", w.zoneMinutes)
                        .put("device", Store.deviceId(ctx))
                    w.title?.let { body.put("title", it) }
                    if (runCatching { LedgerClient.post(c, "/report", body) }.getOrNull() == 200) Store.setReported(ctx, "workout", day, w.zoneMinutes)
                }
            }
        }
        // Steps walked this Day, as a running total like zone minutes.
        val steps = sources.optJSONObject("steps")
        if (steps != null && steps.optBoolean("on")) {
            Health.stepsSince(ctx, java.time.Instant.ofEpochMilli(dayStart), to)?.toInt()?.let { n ->
                if (n > Store.reported(ctx, "steps", day)) {
                    val body = JSONObject().put("source", "steps").put("day", day).put("minutes", n)
                        .put("device", Store.deviceId(ctx))
                    if (runCatching { LedgerClient.post(c, "/report", body) }.getOrNull() == 200) Store.setReported(ctx, "steps", day, n)
                }
            }
        }
    }

    /** Whether Focused time could be growing: there are sources of it, and the screen is on or sound is playing. */
    private fun focusing(ctx: Context, status: JSONObject): Boolean =
        focusPackages(status).isNotEmpty() &&
            (ctx.getSystemService(PowerManager::class.java).isInteractive || ctx.getSystemService(AudioManager::class.java).isMusicActive)

    /**
     * Sends each Focused time source's minutes so far on `day` (its apps', its
     * sites', and listening to it, together; until `until`, for a Day already
     * over), when they have grown.
     */
    private fun reportFocus(ctx: Context, c: Connection, status: JSONObject, zone: ZoneId, end: LocalTime, day: String, until: Long? = null) {
        val focus = focusPackages(status)
        if (focus.isEmpty()) return
        val dayStart = LocalDate.parse(day).atTime(end).atZone(zone).toInstant().toEpochMilli()
        val spans = focusSpans(ctx, status, focus, dayStart, until ?: System.currentTimeMillis(), bedtime(day, zone, status)) ?: return
        for (id in focus.values.toSet()) {
            val windows = spans[id] ?: emptyList()
            val millis = windows.sumOf { it.to - it.from }
            // Still counting when the log was read: note when its next minute is up.
            if (until == null && windows.lastOrNull()?.let { UsageLog.now() - it.to < 1_000 } == true) untilMinute = minOf(untilMinute ?: 60_000L, 60_000 - millis % 60_000)
            val total = (millis / 60_000).toInt()
            if (total <= Store.reported(ctx, id, day)) continue
            val body = JSONObject().put("source", id).put("day", day).put("minutes", total)
                .put("device", Store.deviceId(ctx))
            if (runCatching { LedgerClient.post(c, "/report", body) }.getOrNull() == 200) Store.setReported(ctx, id, day, total)
        }
    }

    /**
     * Sends Health Connect's sleep sessions: the last three days when they
     * change, and once a Day half a year back (as far as Health Connect
     * allows), so sessions edited or synced late still arrive.
     */
    private fun reportSleep(ctx: Context, c: Connection, day: String) {
        val flag = "sleep_backfill_$day"
        val backfill = !Store.flag(ctx, flag)
        val since = Instant.now().minus(java.time.Duration.ofDays(if (backfill) 183 else 3))
        val nights = Health.sleepSince(ctx, since) ?: return
        val sessions = JSONArray()
        for (n in nights) {
            val s = JSONObject().put("start", n.start.toString()).put("end", n.end.toString())
                .put("asleep", n.asleep).put("stages", n.stages)
            n.origin?.let { s.put("origin", it) }
            sessions.put(s)
        }
        val text = sessions.toString()
        if (!backfill && text == Store.sent(ctx, "sleep")) return
        val body = JSONObject().put("device", Store.deviceId(ctx)).put("since", since.toString()).put("sessions", sessions)
        if (runCatching { LedgerClient.post(c, "/sleep", body) }.getOrNull() == 200) {
            if (backfill) Store.setFlag(ctx, flag)
            Store.setSent(ctx, "sleep", text)
        }
    }

    /** Where [UsageLog.shared] starts: a lookback before yesterday's Day, so today's and yesterday's reads all stay in it. */
    private fun sharedFrom(day: String, zone: ZoneId, end: LocalTime): Long =
        LocalDate.parse(day).minusDays(1).atTime(end).atZone(zone).toInstant().toEpochMilli() - UsageLog.LOOKBACK_MS

    /** Whole minutes in each package, from its `spans`. */
    private fun minutesOf(spans: List<UsageLog.ForegroundSpan>): Map<String, Int> =
        spans.groupBy { it.pkg }.mapValues { (_, own) -> (own.sumOf { it.end - it.start } / 60_000).toInt() }

    /** Only the time someone was at the phone ([Presence]), for Focused time. */
    private fun whilePresent(ctx: Context): Clip {
        val windows = Store.presence(ctx)
        val since = Store.presenceSince(ctx)
        return { start, end, openedAt, part -> Presence.clip(start, end, windows, since, openedAt, part) }
    }

    /** As [minutesOf], split into clock hours: per package, 24 numbers, midnight first, each at most 60. */
    private fun hoursOf(spans: List<UsageLog.ForegroundSpan>, zone: ZoneId): Map<String, IntArray> {
        val millis = mutableMapOf<String, LongArray>()
        for (s in spans) addByHour(millis.getOrPut(s.pkg) { LongArray(24) }, s.start, s.end, zone)
        return millis.mapValues { (_, ms) -> hourMinutes(ms) }
    }

    /** Adds [start, end) to `hours`, milliseconds per clock hour, midnight first. */
    private fun addByHour(hours: LongArray, start: Long, end: Long, zone: ZoneId) {
        var at = start
        while (at < end) {
            val local = Instant.ofEpochMilli(at).atZone(zone)
            val nextHour = local.truncatedTo(java.time.temporal.ChronoUnit.HOURS).plusHours(1).toInstant().toEpochMilli()
            val until = minOf(end, nextHour)
            hours[local.hour] += until - at
            at = until
        }
    }

    private fun hourMinutes(ms: LongArray) = IntArray(24) { minOf(60, Math.round(ms[it] / 60_000.0).toInt()) }

    /**
     * Stretches one of `packages` (null: any app) spent in the foreground with
     * the screen on during [fromMillis, toMillis), including an app already in
     * front when the window opened. Null without usage access.
     */
    private fun foregroundSpans(
        ctx: Context, packages: Set<String>?, fromMillis: Long, toMillis: Long = System.currentTimeMillis(),
    ): List<UsageLog.ForegroundSpan>? {
        if (!Permissions.usageAccess(ctx)) return null
        val events = UsageLog.events(ctx, fromMillis - UsageLog.LOOKBACK_MS, toMillis)
        return UsageLog.foregroundSpans(events, packages, fromMillis, toMillis, UsageLog.now())
    }

    /**
     * As [foregroundSpans], for blocked apps: a blocked browser's time on
     * blocked sites is left out, since it counts as the site's ([siteHours]).
     */
    private fun blockedAppSpans(
        ctx: Context, status: JSONObject, packages: Set<String>, fromMillis: Long, toMillis: Long,
    ): List<UsageLog.ForegroundSpan>? {
        val spans = foregroundSpans(ctx, packages, fromMillis, toMillis) ?: return null
        val rules = SiteRules(status)
        if (rules.sites.isEmpty()) return spans
        val marks = Store.siteMarks(ctx)
        return spans.flatMap { s ->
            val own = marks[s.pkg] ?: return@flatMap listOf(s)
            buildList { Sites.outside(own, s.start, s.end, { rules.blocking(it) != null }) { a, b -> add(s.copy(start = a, end = b)) } }
        }
    }

    /**
     * Calls `span` for each stretch a browser spent in the foreground with the
     * screen on, showing one host, during [fromMillis, toMillis): its
     * foreground spans cut at the host changes the accessibility service
     * logged. The last argument is when that host actually came to the front
     * (possibly before `fromMillis`), for [Presence]. Nothing without usage
     * access, or if the service never logged a site.
     */
    private fun siteSpans(
        ctx: Context, fromMillis: Long, toMillis: Long = System.currentTimeMillis(), span: (String, String, Long, Long, Long) -> Unit,
    ) {
        val marks = Store.siteMarks(ctx)
        if (marks.isEmpty()) return
        for (s in foregroundSpans(ctx, marks.keys, fromMillis, toMillis) ?: return) {
            Sites.split(marks.getValue(s.pkg), s.openedAt, s.end) { host, a, b ->
                val start = maxOf(a, fromMillis)
                if (b > start) span(s.pkg, host, start, b, a)
            }
        }
    }

    /** The focus sources' `site:` members, as domain to source id. */
    private fun focusSites(focus: Map<String, String>): Map<String, String> =
        focus.mapNotNull { (member, id) -> Sites.domain(member)?.let { it to id } }.toMap()

    /**
     * Each focus source's counted time between `from` and `to`, merged where
     * it overlaps (a browser that is itself a member, on one of the source's
     * sites, counts once): its apps and sites in front while someone was at
     * the phone ([Presence]), and listening to its apps out of sight before
     * `bedtime`, while nothing else was in front ([Listening], ADR 0020). Null
     * without usage access.
     */
    private fun focusSpans(
        ctx: Context, status: JSONObject, focus: Map<String, String>, from: Long, to: Long, bedtime: Long,
    ): Map<String, List<Presence.Window>>? {
        val counted = mutableMapOf<String, MutableList<Presence.Window>>()
        // All the time each source was in front, present or not: no other source's listening counts then.
        val inFront = mutableMapOf<String, MutableList<Presence.Window>>()
        val clip = whilePresent(ctx)
        fun add(id: String, a: Long, b: Long, openedAt: Long) {
            inFront.getOrPut(id) { mutableListOf() }.add(Presence.Window(a, b))
            clip(a, b, openedAt) { x, y -> counted.getOrPut(id) { mutableListOf() }.add(Presence.Window(x, y)) }
        }
        val apps = focus.keys.filterNot { it.startsWith(Sites.PREFIX) }.toSet()
        for (s in foregroundSpans(ctx, apps, from, to) ?: return null) add(focus.getValue(s.pkg), s.start, s.end, s.openedAt)
        val sites = focusSites(focus)
        if (sites.isNotEmpty()) siteSpans(ctx, from, to) { _, host, a, b, openedAt ->
            Sites.match(host, sites.keys)?.let { add(sites.getValue(it), a, b, openedAt) }
        }
        val sound = Store.sound(ctx)
        if (sound.isNotEmpty() && apps.isNotEmpty()) {
            val services = mutableMapOf<String, MutableList<Presence.Window>>()
            serviceSpans(ctx, apps, from, to) { pkg, a, b -> services.getOrPut(focus.getValue(pkg)) { mutableListOf() }.add(Presence.Window(a, b)) }
            if (services.isNotEmpty()) {
                val distractions = distractionSpans(ctx, status, blockedPackages(ctx, status), from, to).map { (a, b) -> Presence.Window(a, b) }
                for ((id, running) in Listening.exclusive(services, from)) {
                    val busy = distractions + inFront.filterKeys { it != id }.values.flatten()
                    counted.getOrPut(id) { mutableListOf() }.addAll(Listening.spans(running, sound, busy, bedtime))
                }
            }
        }
        return counted.mapValues { Listening.union(it.value) }
    }

    /** When Curfew starts at the end of Day `day`: listening stops counting then (ADR 0020). */
    private fun bedtime(day: String, zone: ZoneId, status: JSONObject): Long {
        val settings = status.optJSONObject("settings")
        val start = time(settings?.optString("curfew_start"), "22:00")
        val end = time(settings?.optString("curfew_end"), "06:00")
        // A Curfew starting after midnight starts on the next date.
        val date = LocalDate.parse(day).let { if (start <= end) it.plusDays(1) else it }
        return date.atTime(start).atZone(zone).toInstant().toEpochMilli()
    }

    /**
     * Calls `span` for each stretch one of `packages` ran a foreground service
     * between `fromMillis` and `toMillis`, as Android logs them: how an app
     * keeps playing with the screen off or another app in front. Keep starts
     * before `fromMillis` for [Listening.exclusive]. Null without usage access.
     */
    private fun serviceSpans(ctx: Context, packages: Set<String>, fromMillis: Long, toMillis: Long, span: (String, Long, Long) -> Unit): Unit? {
        if (!Permissions.usageAccess(ctx)) return null
        // A Day back, for a service started earlier and still running.
        val events = UsageLog.events(ctx, fromMillis - UsageLog.LOOKBACK_MS, toMillis)
        val running = mutableMapOf<String, MutableSet<String>>()
        val since = mutableMapOf<String, Long>()
        fun close(pkg: String, at: Long) {
            val start = since.remove(pkg) ?: return
            running.remove(pkg)
            val b = minOf(at, toMillis)
            if (b > maxOf(start, fromMillis)) span(pkg, start, b)
        }
        for (e in events) {
            val pkg = e.pkg
            when (e.type) {
                UsageEvents.Event.FOREGROUND_SERVICE_START -> if (pkg in packages) {
                    if (pkg !in since) since[pkg] = e.at
                    running.getOrPut(pkg) { mutableSetOf() }.add(e.cls)
                }
                UsageEvents.Event.FOREGROUND_SERVICE_STOP -> running[pkg]?.let { classes ->
                    classes.remove(e.cls)
                    if (classes.isEmpty()) close(pkg, e.at)
                }
                // Nothing outlives a restart.
                UsageEvents.Event.DEVICE_SHUTDOWN, UsageEvents.Event.DEVICE_STARTUP -> since.keys.toList().forEach { close(it, e.at) }
            }
        }
        since.keys.toList().forEach { close(it, minOf(toMillis, UsageLog.now())) }
        return Unit
    }

    /**
     * Minutes on blocked sites between `from` and `to`, per blocked domain
     * (the blocklist's entry, so m.youtube.com counts as youtube.com) and
     * clock hour, as [hoursOf] gives apps.
     */
    private fun siteHours(ctx: Context, status: JSONObject, from: Long, to: Long, zone: ZoneId): Map<String, IntArray> {
        val rules = SiteRules(status)
        if (rules.sites.isEmpty()) return emptyMap()
        val millis = mutableMapOf<String, LongArray>()
        siteSpans(ctx, from, to) { _, host, a, b, _ ->
            val domain = rules.blocking(host) ?: return@siteSpans
            addByHour(millis.getOrPut(domain) { LongArray(24) }, a, b, zone)
        }
        return millis.mapValues { (_, ms) -> hourMinutes(ms) }.filterValues { h -> h.any { it > 0 } }
    }

    /**
     * Sends this Day's Distraction minutes per app and clock hour, for Trends,
     * when they have changed; once the Day turns, yesterday's last minutes too.
     * Apps are named by their label, as "In Distractions today" shows them, and
     * blocked sites by their domain.
     */
    private fun reportUsage(
        ctx: Context, c: Connection, today: JSONObject, todayZone: ZoneId, todayEnd: LocalTime, day: String,
        before: JSONObject, beforeZone: ZoneId, beforeEnd: LocalTime,
    ) {
        val yesterday = LocalDate.parse(day).minusDays(1).toString()
        val dayStart = LocalDate.parse(day).atTime(todayEnd).atZone(todayZone).toInstant().toEpochMilli()
        for (d in listOf(yesterday, day)) {
            if (d == yesterday && Store.flag(ctx, "usage_final_$d")) continue
            // Yesterday by the rules it ended with, up to where today began.
            val status = if (d == yesterday) before else today
            val zone = if (d == yesterday) beforeZone else todayZone
            val end = if (d == yesterday) beforeEnd else todayEnd
            val packages = blockedPackages(ctx, status)
            val focus = focusPackages(status)
            val from = LocalDate.parse(d).atTime(end).atZone(zone).toInstant().toEpochMilli()
            val to = if (d == yesterday) dayStart else LocalDate.parse(d).plusDays(1).atTime(end).atZone(zone).toInstant().toEpochMilli()
            val hours = if (packages.isEmpty()) emptyMap() else hoursOf(blockedAppSpans(ctx, status, packages, from, to) ?: return, zone)
            val pm = ctx.packageManager
            val apps = JSONObject()
            val lists = JSONObject()
            for ((pkg, h) in hours.toSortedMap()) {
                if (h.all { it == 0 }) continue
                val label = runCatching { pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString() }.getOrDefault(pkg)
                apps.put(label, JSONArray(h.toList()))
                blocklistOf(ctx, status, pkg)?.let { lists.put(label, it) }
            }
            // Blocked sites, by domain; a browser that is blocked too was counted without them.
            for ((domain, h) in siteHours(ctx, status, from, to, zone).toSortedMap()) {
                apps.put(domain, JSONArray(h.toList()))
                siteBlocklistOf(status, domain)?.let { lists.put(domain, it) }
            }
            val found = focusStretches(ctx, status, focus, from, to, bedtime(d, zone, status))
            val stretches = JSONArray(found.map { it.minutes })
            // The same stretches with their starts and sources; an older Ledger ignores these and keeps the lengths.
            val timed = JSONArray()
            for (s in found) timed.put(JSONObject().put("start", Instant.ofEpochMilli(s.start).toString()).put("minutes", s.minutes).put("source", s.source))
            // When Distraction apps and sites were in use, for what came before each focus stretch.
            val spans = JSONArray()
            for ((a, b) in distractionSpans(ctx, status, packages, from, to)) spans.put(JSONArray().put(Instant.ofEpochMilli(a).toString()).put(Instant.ofEpochMilli(b).toString()))
            val opens = Store.attempts(ctx, d).values.sum()
            val walked = Store.closedWithoutTearing(ctx, d)
            val body = JSONObject().put("device", Store.deviceId(ctx)).put("day", d).put("apps", apps).put("lists", lists)
                .put("stretches", stretches).put("timed_stretches", timed).put("distraction_spans", spans).put("opens", opens).put("walked", walked)
            // Spans and starts change only when the minutes or stretches above do (or within a minute of it), so they don't count here.
            val text = "$apps|$stretches|$opens|$walked"
            if (d == day && text == Store.usageSent(ctx, d)) continue
            if (runCatching { LedgerClient.post(c, "/usage", body) }.getOrNull() == 200) {
                if (d == yesterday) Store.setFlag(ctx, "usage_final_$d") else Store.setUsageSent(ctx, d, text)
            }
        }
    }

    /**
     * Every app's minutes per clock hour, with when each was in front and
     * when the screen was touched, so the Ledger can count one device at a
     * time (ADR 0023), for Distraction time's All apps
     * view: today's and any of the Days before it not yet sent whole, newest
     * first, so a first run brings the Days Android still has. The home
     * screen and System UI are left out: they are what's between apps.
     * Separate from [reportUsage], whose minutes count as Distraction time.
     */
    private fun reportApps(ctx: Context, c: Connection, zone: ZoneId, end: LocalTime, day: String) {
        val pm = ctx.packageManager
        val home = pm.resolveActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME), PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo?.packageName
        val today = LocalDate.parse(day)
        fun startOf(date: LocalDate) = date.atTime(end).atZone(zone).toInstant().toEpochMilli()
        // Nothing since yesterday began is more likely a log Android wouldn't show than two unused Days.
        if (UsageLog.events(ctx, startOf(today.minusDays(1)), UsageLog.now()).isEmpty()) return
        val due = (0L..APP_DAYS).map(today::minusDays).filter { it == today || !Store.flag(ctx, "apps_final_$it") }
        // Where Android's log starts, or at least the Day before any sent here. A long read, so only once there's such a Day to send.
        val logStart by lazy { UsageLog.events(ctx, startOf(today.minusDays(APP_DAYS + 1)), UsageLog.now()).firstOrNull()?.at }
        val self = JSONObject().put("name", Settings.Global.getString(ctx.contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL)
            .put("tablet", ctx.resources.configuration.smallestScreenWidthDp >= 600)
        for (date in due) {
            val from = startOf(date)
            // A Day the log starts partway through would come out short, so it isn't sent.
            if (date < today.minusDays(1) && (logStart ?: return) >= from) {
                Store.setFlag(ctx, "apps_final_$date")
                continue
            }
            val minutes = JSONObject()
            val to = startOf(date.plusDays(1))
            val spans = foregroundSpans(ctx, null, from, to) ?: return
            for ((pkg, h) in hoursOf(spans, zone).toSortedMap()) {
                if (pkg != home && pkg != "com.android.systemui" && h.any { it > 0 }) minutes.put(pkg, JSONArray(h.toList()))
            }
            val text = "$date|$minutes"
            if (date == today && text == Store.sent(ctx, "apps")) continue
            val apps = JSONObject()
            for (pkg in minutes.keys()) {
                val info = runCatching { pm.getApplicationInfo(pkg, 0) }.getOrNull()
                val app = JSONObject().put("label", info?.let { pm.getApplicationLabel(it).toString() } ?: pkg)
                if (info?.category == ApplicationInfo.CATEGORY_GAME) app.put("game", true)
                if (pkg == ctx.packageName || pm.getLaunchIntentForPackage(pkg) == null) app.put("part", true)
                apps.put(pkg, app)
            }
            val body = JSONObject().put("device", Store.deviceId(ctx)).put("from", self).put("day", date.toString()).put("minutes", minutes).put("apps", apps)
                .put("timeline", timeline(spans.filter { minutes.has(it.pkg) }, Store.touches(ctx), from, to))
            // A Ledger that can't be reached, or is too old to take them, gets them all next time.
            if (runCatching { LedgerClient.post(c, "/apps", body) }.getOrNull() != 200) return
            if (date == today) Store.setSent(ctx, "apps", text) else Store.setFlag(ctx, "apps_final_$date")
        }
    }

    /** [spans] by app, one app's that follow on joined, and the [touches] between [from] and [to], in whole seconds. */
    private fun timeline(spans: List<UsageLog.ForegroundSpan>, touches: List<Presence.Window>, from: Long, to: Long): JSONObject {
        fun pair(a: Long, b: Long) = JSONArray().put(a / 1000).put(b / 1000)
        val front = JSONObject()
        for ((pkg, a, b) in UsageLog.joined(spans)) {
            if (a / 1000 == b / 1000) continue
            (front.optJSONArray(pkg) ?: JSONArray().also { front.put(pkg, it) }).put(pair(a, b))
        }
        val touched = JSONArray()
        for (t in touches) if (minOf(t.to, to) / 1000 > maxOf(t.from, from) / 1000) touched.put(pair(maxOf(t.from, from), minOf(t.to, to)))
        return JSONObject().put("front", front).put("touched", touched)
    }

    /** Each switched-on Focused time source's members (packages and `site:` domains), by member. */
    private fun focusPackages(status: JSONObject): Map<String, String> {
        val sources = status.optJSONObject("settings")?.optJSONObject("sources") ?: return emptyMap()
        val out = mutableMapOf<String, String>()
        for (id in sources.keys()) {
            val s = sources.getJSONObject(id)
            if (s.optString("kind") == "focus" && s.optBoolean("on")) strings(s.optJSONArray("packages")).forEach { out[it] = id }
        }
        return out
    }

    /** One focus stretch: its source's id, when it started (epoch milliseconds), and its whole minutes. */
    private data class FocusStretch(val source: String, val start: Long, val minutes: Int)

    /**
     * When Distraction apps (`packages`) and blocked sites were in front with
     * the screen on between `from` and `to`, as [start, end] in epoch
     * milliseconds, oldest first: the same spans the minutes per hour are
     * added up from, with overlaps and gaps under a minute joined. Empty
     * without usage access.
     */
    private fun distractionSpans(ctx: Context, status: JSONObject, packages: Set<String>, from: Long, to: Long): List<Pair<Long, Long>> {
        val spans = mutableListOf<Pair<Long, Long>>()
        if (packages.isNotEmpty()) foregroundSpans(ctx, packages, from, to)?.forEach { spans.add(it.start to it.end) }
        val rules = SiteRules(status)
        if (rules.sites.isNotEmpty()) siteSpans(ctx, from, to) { _, host, a, b, _ -> if (rules.blocking(host) != null) spans.add(a to b) }
        val out = mutableListOf<Pair<Long, Long>>()
        for ((a, b) in spans.sortedBy { it.first }) {
            val last = out.lastOrNull()
            if (last != null && a - last.second < 60_000) out[out.size - 1] = last.first to maxOf(last.second, b) else out.add(a to b)
        }
        return out
    }

    /**
     * Unbroken stretches in focus apps and sites between `from` and `to`, in
     * whole minutes, with when each started and its source. Switching between
     * apps or sites of the same source, or leaving for under 2 minutes,
     * doesn't break a stretch. Only time someone was at the phone counts
     * ([Presence]): an app left open stops counting 3 minutes after the last
     * tap, scroll, or keystroke. Listening to a focus app out of sight counts
     * too ([Listening]).
     */
    private fun focusStretches(ctx: Context, status: JSONObject, focus: Map<String, String>, from: Long, to: Long, bedtime: Long): List<FocusStretch> {
        if (focus.isEmpty()) return emptyList()
        val spans = (focusSpans(ctx, status, focus, from, to, bedtime) ?: return emptyList())
            .flatMap { (source, windows) -> windows.map { Triple(source, it.from, it.to) } }
        val out = mutableListOf<FocusStretch>()
        var source: String? = null
        var start = 0L
        var stop = 0L
        for ((s, a, b) in spans.sortedBy { it.second }) {
            if (s == source && a - stop < 120_000) { stop = maxOf(stop, b); continue }
            source?.let { out.add(FocusStretch(it, start, ((stop - start) / 60_000).toInt())) }
            source = s; start = a; stop = b
        }
        source?.let { out.add(FocusStretch(it, start, ((stop - start) / 60_000).toInt())) }
        return out.filter { it.minutes >= 1 }
    }

    /** The day's Distraction minutes (apps and blocked sites) and blocked opens, for Trends. */
    fun usage(ctx: Context): JSONObject? {
        val status = Store.lastStatus(ctx) ?: return null
        val decision = tickless(ctx, status)
        val apps = blockedPackages(ctx, status)
        val zone = runCatching { ZoneId.of(status.optJSONObject("settings")?.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
        val end = time(status.optJSONObject("settings")?.optString("curfew_end"), "06:00")
        val from = LocalDate.parse(decision).atTime(end).atZone(zone).toInstant().toEpochMilli()
        var minutes: Map<String, Int> = emptyMap()
        var sites: Map<String, IntArray> = emptyMap()
        UsageLog.shared(ctx, sharedFrom(decision, zone, end)) {
            // Without usage access the minutes are unknown, but opens are still counted.
            minutes = minutesOf(blockedAppSpans(ctx, status, apps, from, UsageLog.now()) ?: emptyList())
            sites = siteHours(ctx, status, from, UsageLog.now(), zone)
        }
        val pm = ctx.packageManager
        val labelled = minutes.map { (pkg, m) ->
            runCatching { pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString() }.getOrDefault(pkg) to m
        } + sites.map { (domain, h) -> domain to h.sum() }
        val list = JSONArray()
        labelled.filter { it.second > 0 }.sortedByDescending { it.second }.forEach { (label, m) ->
            list.put(JSONObject().put("label", label).put("minutes", m))
        }
        val attempts = Store.attempts(ctx, decision)
        val opened = JSONArray()
        attempts.filterKeys { it != "unknown" }.entries.sortedByDescending { it.value }.forEach { (pkg, n) ->
            // A blocked site counts as "site:youtube.com"; it shows as its domain.
            val label = if (pkg.startsWith(Sites.PREFIX)) pkg.removePrefix(Sites.PREFIX)
                else runCatching { pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString() }.getOrDefault(pkg)
            opened.put(JSONObject().put("label", label).put("count", n))
        }
        return JSONObject()
            .put("measured", Permissions.usageAccess(ctx))
            .put("attempts", opened)
            .put("apps", list)
            .put("blockedOpens", attempts.values.sum())
            .put("closedWithoutTearing", Store.closedWithoutTearing(ctx, decision))
    }

    /** The switched-on blocklist (its id) that blocks `pkg`: the one naming
     *  it, or, for a game, one that blocks every game. Null if neither. */
    private fun blocklistOf(ctx: Context, status: JSONObject, pkg: String): String? {
        val lists = status.optJSONObject("settings")?.optJSONObject("blocklists") ?: return null
        val on = lists.keys().asSequence().filter { lists.optJSONObject(it)?.optBoolean("on") == true }.toList()
        // An app switched off on a list isn't blocked by it, as for sites below.
        fun names(id: String, entry: String): Boolean {
            val apps = lists.optJSONObject(id)?.optJSONArray("apps") ?: return false
            return (0 until apps.length()).any { apps.optJSONObject(it)?.let { a -> a.optString("package") == entry && a.optBoolean("on", true) } == true }
        }
        on.firstOrNull { names(it, pkg) }?.let { return it }
        val game = runCatching { ctx.packageManager.getApplicationInfo(pkg, 0).category == ApplicationInfo.CATEGORY_GAME }.getOrDefault(false)
        return if (game) on.firstOrNull { names(it, "category:game") } else null
    }

    /** The switched-on blocklist (its id) that blocks the site `domain`: the
     *  one naming it, or, for a maintained list's domain, one naming a list. */
    private fun siteBlocklistOf(status: JSONObject, domain: String): String? {
        val lists = status.optJSONObject("settings")?.optJSONObject("blocklists") ?: return null
        val on = lists.keys().asSequence().filter { lists.optJSONObject(it)?.optBoolean("on") == true }.toList()
        fun sites(id: String): List<String> {
            val sites = lists.optJSONObject(id)?.optJSONArray("sites") ?: return emptyList()
            return (0 until sites.length()).mapNotNull { sites.optJSONObject(it)?.takeIf { s -> s.optBoolean("on", true) && !s.optBoolean("allowed") }?.optString("site") }
        }
        on.firstOrNull { domain in sites(it) }?.let { return it }
        // The status names a maintained list's domains but not which list each came from.
        return on.firstOrNull { id -> sites(id).any { it.startsWith("list:") } }
    }

    /** Today's Day from a cached status, without contacting the Ledger. */
    fun tickless(ctx: Context, status: JSONObject?): String {
        val settings = status?.optJSONObject("settings")
        val zone = runCatching { ZoneId.of(settings?.optString("time_zone")) }.getOrElse { ZoneId.systemDefault() }
        val end = time(settings?.optString("curfew_end"), "06:00")
        val local = Instant.now().atZone(zone)
        return (if (local.toLocalTime() < end) local.toLocalDate().minusDays(1) else local.toLocalDate()).toString()
    }

    /** Asks the Ledger to Redeem `count` Vouchers, then applies the result at once:
     *  as [redeem] answers. What the phone has to report goes out after, so
     *  "Why now?" doesn't wait for it. */
    fun tear(ctx: Context, count: Int = 1): Boolean? {
        val torn = redeem(ctx, count) ?: return null
        val app = ctx.applicationContext
        afterTear(applyNow = { apply(app) }) { tick(app) }
        return torn
    }

    private val ticks = Executors.newSingleThreadExecutor()

    internal fun afterTear(executor: Executor = ticks, applyNow: () -> Unit, tick: () -> Unit) {
        applyNow()
        executor.execute(tick)
    }

    /** Asks the Ledger to Redeem `count` Vouchers without applying the result,
     *  for a caller that answers first and runs tick() after: true if it did,
     *  false if it said no (no Vouchers, or Curfew), or null with no answer. */
    @Synchronized
    fun redeem(ctx: Context, count: Int = 1): Boolean? {
        val c = Store.connection(ctx) ?: return null
        // A tear whose answer never came keeps its id for two minutes, so
        // tearing again then can't spend a second Voucher if the first went through.
        val now = SystemClock.elapsedRealtime()
        val tear = unanswered?.takeIf { it.count == count && now - it.since < UNANSWERED_MS }
            ?: Tear(java.util.UUID.randomUUID().toString(), count, now)
        val code = runCatching { LedgerClient.post(c, "/redeem?count=$count&id=${tear.id}") }.getOrNull()
        unanswered = if (code == null || code >= 500) tear else null
        return when {
            code == 200 -> true
            code != null && code in 400..499 -> false
            else -> null
        }
    }

    private class Tear(val id: String, val count: Int, val since: Long)
    private var unanswered: Tear? = null
    private const val UNANSWERED_MS = 120_000L

    /** Used until the Workout source carries a Workout heart rate, as the Ledger's default. */
    private const val DEFAULT_WORKOUT_HEART_RATE = 150

    /** Chromium browsers that read a managed URLBlocklist, every release channel. */
    private val BROWSERS = listOf(
        "com.android.chrome", "com.chrome.beta", "com.chrome.dev", "com.chrome.canary", "org.chromium.chrome",
        "com.brave.browser", "com.brave.browser_beta", "com.brave.browser_nightly",
    )
}
