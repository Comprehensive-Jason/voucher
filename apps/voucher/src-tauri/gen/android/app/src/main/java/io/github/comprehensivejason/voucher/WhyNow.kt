package io.github.comprehensivejason.voucher

import android.app.Notification
import android.app.PendingIntent
import android.content.Context
import android.util.TypedValue
import android.widget.RemoteViews

/**
 * The answers on the "Why now?" notification. Android gives a notification
 * three buttons at most, so this draws its own: collapsed, the three reasons
 * tapped most lately; expanded, all of them.
 */
object WhyNow {
    /** A reason as the Ledger and Trends know it, and [short] for the collapsed row. */
    data class Reason(val label: String, val short: String = label) {
        /** How the Ledger keeps it. */
        val kept = label.lowercase()
    }

    /** The app's reasons (REASONS in notes.svelte.ts), as the expanded rows show them. */
    private val ROWS = listOf(
        listOf(Reason("Bored"), Reason("Tired"), Reason("Anxious")),
        listOf(Reason("Avoiding a task", "Avoiding"), Reason("Waiting")),
        listOf(Reason("Urgent"), Reason("Habit")),
    )
    val ALL = ROWS.flatten()

    /** Before there are answers to go by. */
    private val FIRST = listOf("bored", "avoiding a task", "tired")

    /** How far back answers count: as far as Trends' "Why you unlock". */
    const val DAYS = 28

    /**
     * The three reasons given most often in [given] (oldest first). On a tie,
     * the one given last wins; [FIRST] fills any places left. They come in
     * [ALL]'s order, not by count, so a button moves only when the three change.
     */
    fun top(given: List<String>): List<Reason> {
        val counts = given.groupingBy { it }.eachCount()
        return ALL.sortedWith(
            compareByDescending<Reason> { counts[it.kept] ?: 0 }
                .thenByDescending { given.lastIndexOf(it.kept) }
                .thenByDescending { it.kept in FIRST },
        ).take(3).sortedBy { ALL.indexOf(it) }
    }

    /** Puts the answers on [b]; [tap] is what tapping one does. */
    fun draw(ctx: Context, b: Notification.Builder, given: List<String>, tap: (Reason) -> PendingIntent) {
        fun chip(layout: Int, reason: Reason, text: String) = RemoteViews(ctx.packageName, layout).apply {
            setTextViewText(R.id.chip, text)
            setContentDescription(R.id.chip, reason.label)
            setOnClickPendingIntent(R.id.chip, tap(reason))
        }
        val quick = RemoteViews(ctx.packageName, R.layout.why_quick)
        for (reason in top(given)) quick.addView(R.id.row, chip(R.layout.why_chip_quick, reason, reason.short))
        // Larger text than this would run a row of three off a narrow phone.
        val size = 14 * ctx.resources.configuration.fontScale.coerceAtMost(1.3f)
        val all = RemoteViews(ctx.packageName, R.layout.why_all)
        for (reasons in ROWS) {
            val row = RemoteViews(ctx.packageName, R.layout.why_row)
            for (reason in reasons) {
                val chip = chip(R.layout.why_chip, reason, reason.label)
                chip.setTextViewTextSize(R.id.chip, TypedValue.COMPLEX_UNIT_DIP, size)
                row.addView(R.id.row, chip)
            }
            all.addView(R.id.rows, row)
        }
        b.setStyle(Notification.DecoratedCustomViewStyle())
            .setCustomContentView(quick)
            .setCustomBigContentView(all)
            // A watch showing the phone's notifications can't draw these views, but it can list every answer as a button.
            .extend(Notification.WearableExtender().addActions(ALL.map { Notification.Action.Builder(null, it.label, tap(it)).build() }))
    }
}
