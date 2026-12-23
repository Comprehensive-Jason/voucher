package io.github.comprehensivejason.voucher

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.CalendarContract
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId

/**
 * The Plans source (ADR 0024): timed events with a place on its chosen
 * calendars pay their whole length once they end, if this phone checked in
 * within reach of the place while they ran. When one starts, a notification
 * offers "Check in"; tapping it opens [PlanCheckInActivity], which takes one
 * location reading. Nothing tracks location in the background, and no
 * place, title, or position leaves the phone: the Ledger hears only each
 * kept plan's start, end, and [Event.ledgerId], and pays each id once.
 */
object Plans {
    /** How far from the event's place a check-in still counts, in meters, before the reading's own accuracy. */
    const val REACH_M = 200f
    /** A reading less accurate than this can't tell one place from the next. */
    const val WORST_ACCURACY_M = 150f
    /** Every check-in offer shares this id, told apart by its occurrence as the tag (Moments use 2, Verdicts 100 up). */
    private const val NOTIFY_ID = 6
    /** How often the calendar is read for an event starting. */
    private const val CHECK_MS = 60_000L
    @Volatile private var checkedAt = 0L
    private const val KEPT_DAYS = 14L

    data class Event(val id: Long, val begin: Long, val end: Long, val place: String) {
        /**
         * One occurrence of the event at one place, so each repeat of a
         * recurring plan checks in on its own, and a plan moved to another
         * place (or time) needs a new check-in there.
         */
        val key get() = "$id@$occurrence"

        /**
         * The occurrence without its event id: the same plan on two chosen
         * calendars, or after the copy that stands for it changes, is still
         * the plan checked in at. A stored [key] ends with it.
         */
        val occurrence get() = "$begin@$end@${place.trim().lowercase().hashCode()}"

        /** Whether one of these stored [key]s checked in at this occurrence, from either calendar's copy. */
        fun checkedIn(keys: Set<String>) = keys.any { it.substringAfter('@') == occurrence }

        /**
         * The plan as the Ledger knows it: its start, end, and a hash of its
         * place, the same on every device with the calendar, so a phone and
         * a tablet that both checked in send one plan, and it pays once.
         */
        val ledgerId get() = "$begin-$end-${Integer.toHexString(place.trim().lowercase().hashCode())}"
    }

    /** Checked-in plans that have ended and that the Ledger hasn't taken yet. */
    fun due(events: List<Event>, checked: Set<String>, sent: Set<String>, now: Long): List<Event> =
        events.filter { it.checkedIn(checked) && it.end <= now && it.ledgerId !in sent }

    /** How far around the reading a place's name is looked up, in km. */
    const val SEARCH_KM = 25.0
    /** How many places the lookup may find for one name; the nearest is measured. */
    const val SEARCH_RESULTS = 5

    /** A coordinate rounded to a tenth of a degree (about 11 km), so a search area shows only the rough area. */
    fun rough(degrees: Double) = Math.round(degrees * 10) / 10.0

    /** A box `km` around a point, as the place lookup takes it: south, west, north, east. */
    fun near(lat: Double, lng: Double, km: Double): List<Double> {
        val dLat = km / 111.0
        val dLng = km / (111.0 * maxOf(Math.cos(Math.toRadians(lat)), 0.01))
        return listOf((lat - dLat).coerceAtLeast(-90.0), (lng - dLng).coerceAtLeast(-180.0), (lat + dLat).coerceAtMost(90.0), (lng + dLng).coerceAtMost(180.0))
    }

    /** Whether a reading `gapM` meters from the place, accurate to within `accuracyM`, checks in. */
    fun reaches(gapM: Float, accuracyM: Float): Boolean = accuracyM <= WORST_ACCURACY_M && gapM <= REACH_M + accuracyM

    fun locationGranted(ctx: Context): Boolean =
        ctx.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED

    /** The switched-on Plans source: its id and its calendars, as (account, name). */
    private data class Source(val id: String, val calendars: Set<Pair<String, String>>)

    /** `cal:<account>|<name>` members as (account, name): account names never hold a bar; calendar names may. */
    fun calendarsOf(members: List<String>): Set<Pair<String, String>> =
        members.filter { it.startsWith("cal:") }.mapNotNull { m ->
            m.removePrefix("cal:").split('|', limit = 2).takeIf { it.size == 2 }?.let { it[0] to it[1] }
        }.toSet()

    /** The switched-on Plans source with a calendar, or null. */
    private fun source(status: JSONObject?): Source? {
        val sources = status?.optJSONObject("settings")?.optJSONObject("sources") ?: return null
        for (id in sources.keys()) {
            val s = sources.optJSONObject(id) ?: continue
            if (s.optString("kind") != "plans" || !s.optBoolean("on")) continue
            val list = s.optJSONArray("packages") ?: continue
            val cals = calendarsOf((0 until list.length()).map { list.optString(it) })
            if (cals.isNotEmpty()) return Source(id, cals)
        }
        return null
    }

    /**
     * The device's calendar ids for those calendars. Two calendars with the
     * same account and name can't be told apart, so neither earns.
     */
    fun chosenIds(rows: List<Triple<Long, String, String>>, cals: Set<Pair<String, String>>): Set<Long> =
        rows.groupBy { it.second to it.third }.filter { (cal, same) -> cal in cals && same.size == 1 }.values.map { it[0].first }.toSet()

    /**
     * The same plan on two chosen calendars (an invite copied to both) is
     * one plan, offered once: the copy with the lowest event id stands for
     * it. A check-in at either copy counts ([Event.checkedIn]).
     */
    fun oncePerPlan(events: List<Event>): List<Event> =
        events.sortedWith(compareBy({ it.begin }, { it.id })).distinctBy { it.ledgerId }

    /** Timed, not declined, not cancelled events with a place on those calendars, between two moments. */
    private fun events(ctx: Context, cals: Set<Pair<String, String>>, from: Long, to: Long): List<Event> {
        if (!Calendars.granted(ctx)) return emptyList()
        val rows = mutableListOf<Triple<Long, String, String>>()
        runCatching {
            ctx.contentResolver.query(
                CalendarContract.Calendars.CONTENT_URI,
                arrayOf(CalendarContract.Calendars._ID, CalendarContract.Calendars.ACCOUNT_NAME, CalendarContract.Calendars.CALENDAR_DISPLAY_NAME),
                null, null, null,
            )?.use { c -> while (c.moveToNext()) rows.add(Triple(c.getLong(0), c.getString(1) ?: "", c.getString(2) ?: "")) }
        }
        val ids = chosenIds(rows, cals)
        if (ids.isEmpty()) return emptyList()
        val uri = CalendarContract.Instances.CONTENT_URI.buildUpon().also {
            ContentUris.appendId(it, from)
            ContentUris.appendId(it, to)
        }.build()
        val projection = arrayOf(
            CalendarContract.Instances.EVENT_ID,
            CalendarContract.Instances.BEGIN,
            CalendarContract.Instances.END,
            CalendarContract.Instances.ALL_DAY,
            CalendarContract.Instances.SELF_ATTENDEE_STATUS,
            CalendarContract.Instances.STATUS,
            CalendarContract.Instances.CALENDAR_ID,
            CalendarContract.Instances.EVENT_LOCATION,
        )
        val out = mutableListOf<Event>()
        runCatching {
            ctx.contentResolver.query(uri, projection, null, null, CalendarContract.Instances.BEGIN)?.use { c ->
                while (c.moveToNext()) {
                    if (c.getLong(6) !in ids || c.getInt(3) == 1) continue
                    if (c.getInt(4) == CalendarContract.Attendees.ATTENDEE_STATUS_DECLINED) continue
                    if (!c.isNull(5) && c.getInt(5) == CalendarContract.Events.STATUS_CANCELED) continue
                    val place = c.getString(7)?.trim().orEmpty()
                    if (place.isEmpty()) continue
                    val (begin, end) = c.getLong(1) to c.getLong(2)
                    // The Ledger takes no plan longer than a day: it would end after its Day stopped taking reports.
                    if (end > begin && end - begin <= 86_400_000L) out.add(Event(c.getLong(0), begin, end, place))
                }
            }
        }
        return oncePerPlan(out)
    }

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("voucher_plans", Context.MODE_PRIVATE)

    /** Occurrences this phone checked in at, as [Event.key]s. */
    private fun checkedIn(ctx: Context): Set<String> = prefs(ctx).getStringSet("checked", emptySet()) ?: emptySet()

    /** Keeps a check-in, and lets go of ones too old to report. */
    fun checkIn(ctx: Context, key: String) {
        val oldest = TrustedClock.nowMillis(ctx) - KEPT_DAYS * 86_400_000L
        val kept = checkedIn(ctx).filter { (it.split('@').getOrNull(2)?.toLongOrNull() ?: 0L) >= oldest }.toMutableSet()
        kept.add(key)
        prefs(ctx).edit().putStringSet("checked", kept).apply()
    }

    /** Plans the Ledger has taken, as [Event.ledgerId]s. */
    private fun sent(ctx: Context): Set<String> = prefs(ctx).getStringSet("sent", emptySet()) ?: emptySet()

    /** Keeps that the Ledger took a plan, and lets go of ones too old to send again. */
    private fun setSent(ctx: Context, ids: Collection<String>) {
        val oldest = TrustedClock.nowMillis(ctx) - KEPT_DAYS * 86_400_000L
        val kept = sent(ctx).filter { (it.split('-').getOrNull(1)?.toLongOrNull() ?: 0L) >= oldest }.toMutableSet()
        kept.addAll(ids)
        prefs(ctx).edit().putStringSet("sent", kept).apply()
    }

    fun isCheckedIn(ctx: Context, e: Event) = e.checkedIn(checkedIn(ctx))

    /**
     * Offers a check-in for each Plans event running now that hasn't had one,
     * once per occurrence, at most once a minute. It needs no Ledger, only
     * its last rules, so a phone offline at the plan still offers. Without
     * notifications or location there is nothing to offer, so none is spent.
     */
    fun check(ctx: Context, status: JSONObject?) {
        val cals = source(status)?.calendars ?: return
        if (!Permissions.notifications(ctx) || !locationGranted(ctx)) return
        val now = TrustedClock.nowMillis(ctx)
        if (now - checkedAt < CHECK_MS) return
        checkedAt = now
        for (e in events(ctx, cals, now - 86_400_000L, now + 60_000L)) {
            if (now < e.begin || now >= e.end || isCheckedIn(ctx, e)) continue
            val day = Instant.ofEpochMilli(e.begin).atZone(ZoneId.systemDefault()).toLocalDate()
            if (Store.once(ctx, "plan-offer-$day-${e.occurrence}")) offer(ctx, e)
        }
    }

    fun dismiss(ctx: Context, e: Event) = ctx.getSystemService(NotificationManager::class.java).cancel(e.key, NOTIFY_ID)

    private fun offer(ctx: Context, e: Event) {
        val open = Intent(ctx, PlanCheckInActivity::class.java)
            // Its own data, so each occurrence's PendingIntent is its own.
            .setData(Uri.fromParts("voucher-plan", e.key, null))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra(PlanCheckInActivity.ID, e.id)
            .putExtra(PlanCheckInActivity.BEGIN, e.begin)
            .putExtra(PlanCheckInActivity.END, e.end)
            .putExtra(PlanCheckInActivity.PLACE, e.place)
        val tap = PendingIntent.getActivity(ctx, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val text = "Check in at ${e.place} to earn this plan's time once it ends."
        val n = Notification.Builder(ctx, Surfaces.PLANS)
            .setSmallIcon(R.drawable.ic_voucher)
            .setContentTitle("Check in?")
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setContentIntent(tap)
            .setTimeoutAfter(e.end - TrustedClock.nowMillis(ctx))
            .setColor(VoucherColors.VOUCHER)
            .addAction(Notification.Action.Builder(null, "Check in", tap).build())
            .build()
        ctx.getSystemService(NotificationManager::class.java).notify(e.key, NOTIFY_ID, n)
    }

    /**
     * Sends each checked-in plan that has ended to the Ledger, one at a time
     * as `POST /plan`. The Ledger picks its Day and pays each id once, so
     * sending again, after a lost reply or from a second device, is safe.
     */
    fun report(ctx: Context, conn: Connection, status: JSONObject) {
        val (id, cals) = source(status) ?: return
        val checked = checkedIn(ctx)
        if (checked.isEmpty()) return
        val now = TrustedClock.nowMillis(ctx)
        val taken = mutableListOf<String>()
        for (e in due(events(ctx, cals, now - 3 * 86_400_000L, now), checked, sent(ctx), now)) {
            val body = JSONObject().put("source", id).put("id", e.ledgerId)
                .put("begin", Instant.ofEpochMilli(e.begin).toString()).put("end", Instant.ofEpochMilli(e.end).toString())
            if (runCatching { LedgerClient.post(conn, "/plan", body) }.getOrNull() == 200) taken.add(e.ledgerId)
        }
        if (taken.isNotEmpty()) setSent(ctx, taken)
    }
}
