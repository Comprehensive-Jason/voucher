package io.github.comprehensivejason.voucher

/**
 * Whether someone is at the phone, for Focused time (ADR 0018). The
 * accessibility service notes each tap, scroll, and bit of typing, in any
 * app; each one makes the next 3 minutes present, as on Windows (ADR 0017).
 * Opening an app counts as one too. Time in a focus app or site outside those
 * stretches is away and earns nothing, so an app left open with the screen on
 * stops counting after 3 minutes.
 */
object Presence {
    /** How long after the last input someone counts as away: the same 3 minutes as Windows. */
    const val AWAY_AFTER_MS = 180_000L
    /** How long one input counts as using this device, against another one in use at the same time (ADR 0023). */
    const val TOUCH_MS = 30_000L

    /** A stretch of presence, [from, to) in epoch milliseconds. */
    data class Window(val from: Long, val to: Long)

    /** `windows` (oldest first, apart) with an input at `at`, good for `lasts`, added: the last one grows, or a new one starts. */
    fun add(windows: List<Window>, at: Long, lasts: Long = AWAY_AFTER_MS): List<Window> {
        val last = windows.lastOrNull() ?: return listOf(Window(at, at + lasts))
        return when {
            at > last.to -> windows + Window(at, at + lasts)
            at + lasts > last.to -> windows.dropLast(1) + Window(last.from, at + lasts)
            else -> windows
        }
    }

    /**
     * Calls `present` for the parts of [start, end) someone was there for:
     * the first 3 minutes after `openedAt` (opening the app was an input, so
     * a stretch continuing across a Day boundary gets no fresh 3 minutes),
     * each window, and everything before `watchedSince`, when the service
     * first noted inputs. With `watchedSince` null (it never has) all of it
     * counts, as before there was an away rule.
     */
    fun clip(
        start: Long, end: Long, windows: List<Window>, watchedSince: Long?,
        openedAt: Long = start, present: (Long, Long) -> Unit,
    ) {
        if (watchedSince == null) { if (end > start) present(start, end); return }
        val cover = (windows + Window(openedAt, openedAt + AWAY_AFTER_MS) + Window(Long.MIN_VALUE, watchedSince)).sortedBy { it.from }
        var from = 0L
        var to = Long.MIN_VALUE
        fun emit() {
            val a = maxOf(from, start)
            val b = minOf(to, end)
            if (b > a) present(a, b)
        }
        for (w in cover) {
            if (w.from > to) { emit(); from = w.from; to = w.to } else to = maxOf(to, w.to)
        }
        emit()
    }
}
