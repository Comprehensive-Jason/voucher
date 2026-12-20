package io.github.comprehensivejason.voucher

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context
import android.os.SystemClock
import kotlin.math.abs

/**
 * Android's log of which app came to the front, and when the screen went off
 * and services ran. A report reads the same Day of it many times over (per
 * app, per site, per source), and every read copies the whole Day out of the
 * system, so a report reads it once ([shared]) and looks through that. The
 * copy is kept, and the next report reads only what was logged since.
 */
object UsageLog {
    class Event(val type: Int, val pkg: String, val cls: String, val at: Long)

    private val KEPT = setOf(
        UsageEvents.Event.ACTIVITY_RESUMED, UsageEvents.Event.ACTIVITY_PAUSED, UsageEvents.Event.SCREEN_NON_INTERACTIVE,
        UsageEvents.Event.FOREGROUND_SERVICE_START, UsageEvents.Event.FOREGROUND_SERVICE_STOP,
        UsageEvents.Event.DEVICE_SHUTDOWN, UsageEvents.Event.DEVICE_STARTUP,
    )

    /** What [shared] read, for the thread it's running on. */
    private class Read(val from: Long, val to: Long, val events: List<Event>)
    private val read = ThreadLocal<Read>()

    /**
     * The last copy read: the log from [from] up to [to], on a clock that was
     * [clock] ahead of the time since boot when all of it was read, at [whole].
     */
    private class Kept(val from: Long, val to: Long, val clock: Long, val whole: Long, val events: List<Event>)
    private var kept: Kept? = null

    /** The end of a kept copy that is read again, for events Android logs a moment after they happen. */
    private const val AGAIN_MS = 60_000L
    /** How long a kept copy is added to before all of it is read again. */
    private const val KEEP_MS = 60 * 60_000L
    /** Set the clock by more than this and Android re-dates its whole log, so all of it is read again. */
    private const val CLOCK_MS = 1_000L

    /** Runs [work], with every read in it that starts at [from] or later answered from one. */
    fun shared(ctx: Context, from: Long, work: () -> Unit) {
        if (!Permissions.usageAccess(ctx)) return work()
        val to = System.currentTimeMillis()
        read.set(Read(from, to, upTo(ctx, from, to)))
        try {
            work()
        } finally {
            read.remove()
        }
    }

    /** How far the log has been read: now, or when [shared] read it. */
    fun now(): Long = read.get()?.to ?: System.currentTimeMillis()

    /** The events from [from] up to [to], oldest first. */
    fun events(ctx: Context, from: Long, to: Long): List<Event> {
        val all = read.get()?.takeIf { from >= it.from } ?: return query(ctx, from, to)
        return all.events.filter { it.at >= from && it.at < to }
    }

    /** The events from [from] up to [to], reading only those the kept copy doesn't have. */
    @Synchronized
    private fun upTo(ctx: Context, from: Long, to: Long): List<Event> {
        val clock = to - SystemClock.elapsedRealtime()
        val last = kept?.takeIf { from >= it.from && to >= it.to && to - it.whole < KEEP_MS && abs(clock - it.clock) < CLOCK_MS }
        val events = if (last == null) query(ctx, from, to) else {
            val again = maxOf(from, last.to - AGAIN_MS)
            join(last.events, from, again, query(ctx, again, to))
        }
        // An empty log is more likely one Android wouldn't show than a Day nothing was opened.
        kept = if (events.isEmpty()) null else Kept(from, to, last?.clock ?: clock, last?.whole ?: to, events)
        return events
    }

    /** How far back to look for an app or service already running when a window opens. */
    internal const val LOOKBACK_MS = 86_400_000L

    /** One stretch [start, end) an app spent in front inside a window; [openedAt] is when it actually came to the front. */
    internal data class ForegroundSpan(val pkg: String, val start: Long, val end: Long, val openedAt: Long)

    /**
     * The stretches [events] (oldest first, including events before [from]) show one of [packages]
     * (null: any app) in the foreground with the screen on during [from, to), stopping at [now].
     */
    internal fun foregroundSpans(
        events: List<Event>, packages: Set<String>?, from: Long, to: Long, now: Long,
    ): List<ForegroundSpan> {
        val out = mutableListOf<ForegroundSpan>()
        var current: String? = null
        var since = 0L
        fun close(at: Long) {
            val pkg = current ?: return
            current = null
            val a = maxOf(since, from)
            val b = minOf(at, to)
            if (b > a) out.add(ForegroundSpan(pkg, a, b, since))
        }
        for (e in events) {
            if (e.at >= to) break
            when (e.type) {
                UsageEvents.Event.ACTIVITY_RESUMED -> {
                    close(e.at)
                    if (packages == null || e.pkg in packages) { current = e.pkg; since = e.at }
                }
                UsageEvents.Event.ACTIVITY_PAUSED -> if (e.pkg == current) close(e.at)
                UsageEvents.Event.SCREEN_NON_INTERACTIVE,
                UsageEvents.Event.DEVICE_SHUTDOWN,
                UsageEvents.Event.DEVICE_STARTUP -> close(e.at)
            }
        }
        close(minOf(to, now))
        return out
    }

    /** [spans] (oldest first) with an app's that follow on within a second as one: it went from one of its screens to another. */
    internal fun joined(spans: List<ForegroundSpan>): List<ForegroundSpan> {
        val out = mutableListOf<ForegroundSpan>()
        for (s in spans) {
            val last = out.lastOrNull()
            if (last != null && last.pkg == s.pkg && s.start - last.end < 1_000) out[out.size - 1] = last.copy(end = maxOf(last.end, s.end)) else out.add(s)
        }
        return out
    }

    /** The events of [old] from [from] up to [again], then [newer], which starts there. */
    internal fun join(old: List<Event>, from: Long, again: Long, newer: List<Event>): List<Event> =
        old.filter { it.at in from until again } + newer

    private fun query(ctx: Context, from: Long, to: Long): List<Event> {
        val events = ctx.getSystemService(UsageStatsManager::class.java).queryEvents(from, to) ?: return emptyList()
        val out = mutableListOf<Event>()
        val e = UsageEvents.Event()
        while (events.hasNextEvent()) {
            events.getNextEvent(e)
            if (e.eventType in KEPT) out.add(Event(e.eventType, e.packageName.orEmpty(), e.className.orEmpty(), e.timeStamp))
        }
        return out
    }
}
