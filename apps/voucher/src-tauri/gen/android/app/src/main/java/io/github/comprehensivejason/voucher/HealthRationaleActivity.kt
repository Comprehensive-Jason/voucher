package io.github.comprehensivejason.voucher

import android.app.Activity
import android.os.Bundle
import android.widget.ScrollView
import android.widget.TextView

/** Why Voucher reads health data, as Health Connect requires every reader to say. */
class HealthRationaleActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val why = TextView(this).apply {
            setPadding(48, 96, 48, 48)
            textSize = 16f
            // Keep this true to what Enforcer.reportHealth and reportSleep send, and WatchLink.
            text = "Voucher reads your heart rate and logged workouts to count zone minutes toward the Workout source, " +
                "your steps to count toward the Steps source, " +
                "and your sleep sessions to show how you slept beside each Day in Trends.\n\n" +
                "Of that, it sends only this to your own Ledger: each Day's zone minutes and number of steps, " +
                "the latest workout's name, and, for each sleep session, the start, the end, the minutes asleep, " +
                "whether sleep stages were recorded, and the app that recorded it. " +
                "If you have a Wear OS watch, it also gets today's progress on Workout and Steps.\n\n" +
                "Your heart rate readings and the sleep stages themselves never leave this device."
        }
        // The text runs past the screen at large font sizes.
        setContentView(ScrollView(this).apply { addView(why) })
    }
}
