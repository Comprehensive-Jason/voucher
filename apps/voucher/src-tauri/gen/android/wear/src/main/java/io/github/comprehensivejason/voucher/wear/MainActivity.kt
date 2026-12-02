package io.github.comprehensivejason.voucher.wear

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent

/** Voucher on the watch: tear a Voucher, and see how today is going. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Glances.last(this) == null) Glances.fetch(this)
        setContent { WatchApp() }
    }
}
