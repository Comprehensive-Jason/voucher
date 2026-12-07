package io.github.comprehensivejason.voucher.wear

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density

/** Voucher on the watch: tear a Voucher, and see how today is going. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Glances.last(this) == null) Glances.fetch(this)
        setContent {
            // The text is part of the drawing (see Grid), placed to the pixel, so the
            // watch's font size setting doesn't scale it: larger, it runs off the slip.
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, 1f)) { WatchApp() }
        }
    }
}
