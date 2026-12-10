package io.github.comprehensivejason.voucher

import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context

/**
 * Android's log of which app came to the front, and when the screen went off
 * and services ran. A report reads the same Day of it many times over (per
 * app, per site, per source), and every read copies the whole Day out of the
 * system, so a report reads it once ([shared]) and looks through that.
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

    /** Runs [work], with every read in it that starts at [from] or later answered from one. */
    fun shared(ctx: Context, from: Long, work: () -> Unit) {
        if (!Permissions.usageAccess(ctx)) return work()
        val to = System.currentTimeMillis()
        read.set(Read(from, to, query(ctx, from, to)))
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
