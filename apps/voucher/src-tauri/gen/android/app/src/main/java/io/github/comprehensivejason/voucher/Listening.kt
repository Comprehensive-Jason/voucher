package io.github.comprehensivejason.voucher

import io.github.comprehensivejason.voucher.Presence.Window

/**
 * Focused time spent listening to a focus app that is out of sight (ADR 0020):
 * a reader app reading a book aloud with the screen off, say, or with Maps in
 * front on a walk. It counts while one of the source's apps runs a foreground
 * service (the way Android keeps playback going in the background) and the
 * phone is playing sound, which the accessibility service notes. Only time
 * nothing else claims counts: no other focus app or site and no Distraction
 * in front with the screen on, so a minute never counts twice and listening
 * through a Distraction earns nothing. It stops at Curfew, so a book left
 * playing overnight earns nothing either.
 */
object Listening {
    /** How often the accessibility service notes that sound is still playing. */
    const val TICK_MS = 30_000L

    /** A note this long after the last one still continues its stretch: a missed tick, or a short pause. */
    private const val JOIN_MS = 45_000L

    /** `windows` (oldest first) with sound playing at `at`: the last stretch reaches it, or a new one starts there. */
    fun extend(windows: List<Window>, at: Long): List<Window> {
        val last = windows.lastOrNull() ?: return listOf(Window(at, at))
        return when {
            at < last.from -> windows
            at - last.to <= JOIN_MS -> windows.dropLast(1) + Window(last.from, maxOf(last.to, at))
            else -> windows + Window(at, at)
        }
    }

    /** `windows` merged where they overlap or are at most `gap` milliseconds apart, oldest first, empty ones dropped. */
    fun union(windows: List<Window>, gap: Long = 0): List<Window> {
        val out = mutableListOf<Window>()
        for (w in windows.filter { it.to > it.from }.sortedBy { it.from }) {
            val last = out.lastOrNull()
            if (last != null && w.from - last.to <= gap) out[out.size - 1] = Window(last.from, maxOf(last.to, w.to)) else out.add(w)
        }
        return out
    }

    /** The time inside both `a` and `b`. */
    fun intersect(a: List<Window>, b: List<Window>): List<Window> {
        val x = union(a)
        val y = union(b)
        val out = mutableListOf<Window>()
        var i = 0
        var j = 0
        while (i < x.size && j < y.size) {
            val from = maxOf(x[i].from, y[j].from)
            val to = minOf(x[i].to, y[j].to)
            if (to > from) out.add(Window(from, to))
            if (x[i].to < y[j].to) i++ else j++
        }
        return out
    }

    /** The time in `a` outside `b`. */
    fun subtract(a: List<Window>, b: List<Window>): List<Window> {
        val cut = union(b)
        val out = mutableListOf<Window>()
        for (w in union(a)) {
            var from = w.from
            for (c in cut) {
                if (c.to <= from || c.from >= w.to) continue
                if (c.from > from) out.add(Window(from, c.from))
                from = maxOf(from, c.to)
            }
            if (w.to > from) out.add(Window(from, w.to))
        }
        return out
    }

    /**
     * Only the most recently started service earns. Push equal starts in
     * reverse id order so the lowest source id wins. Keep the real starts
     * until we know who was playing at the reporting boundary `from`.
     */
    fun exclusive(services: Map<String, List<Window>>, from: Long = Long.MIN_VALUE): Map<String, List<Window>> {
        data class Service(val id: String, val window: Window)
        val starts = services.flatMap { (id, windows) -> windows.map { Service(id, it) } }
            .sortedWith(compareBy<Service> { it.window.from }.thenByDescending { it.id })
        val active = ArrayDeque<Service>()
        val out = services.keys.associateWith { mutableListOf<Window>() }
        var at = from
        for ((i, service) in starts.withIndex()) {
            active.addLast(service)
            at = maxOf(at, service.window.from)
            val next = starts.getOrNull(i + 1)?.window?.from ?: Long.MAX_VALUE
            // When a service ends, the previous one can earn again.
            while (at < next && active.isNotEmpty()) {
                val (id, window) = active.last()
                val end = minOf(next, window.to)
                if (end > at) {
                    out.getValue(id).add(Window(at, end))
                    at = end
                }
                if (window.to <= next) active.removeLast()
            }
        }
        return out.mapValues { union(it.value) }
    }

    /**
     * The time listening counts for one source: while its apps ran a
     * foreground service (`services`) and sound played (`sound`), before
     * `until` (Curfew), and outside `busy`, when something else was in front.
     */
    fun spans(services: List<Window>, sound: List<Window>, busy: List<Window>, until: Long): List<Window> =
        subtract(intersect(intersect(services, sound), listOf(Window(Long.MIN_VALUE, until))), busy)
}
