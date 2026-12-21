package io.github.comprehensivejason.voucher

import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.appcompat.app.AppCompatActivity

/**
 * Brief fullscreen task used when Voucher itself is open in split screen
 * alongside a blocked app. Opening a separate-affinity fullscreen task
 * dismisses the split without destroying [MainActivity] (which would tear down
 * Tauri's runtime) or pressing Home (which lets video apps enter
 * picture-in-picture); it then hands off to [MainActivity] fullscreen.
 */
class SplitExitActivity : AppCompatActivity() {
    private val main = Handler(Looper.getMainLooper())
    private var handedOff = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
    }

    override fun onResume() {
        super.onResume()
        if (handedOff) return
        handedOff = true
        val route = intent.getStringExtra("route")
        // Give WindowManager a beat to settle the fullscreen transition so
        // MainActivity is brought back fullscreen rather than into the old split.
        main.postDelayed({
            if (route != null) Store.setPendingRoute(this, route)
            startActivity(
                Intent(this, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
                    .apply { if (route != null) putExtra("route", route) },
            )
            finish()
        }, HANDOFF_MS)
    }

    override fun onDestroy() {
        main.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    private companion object {
        const val HANDOFF_MS = 120L
    }
}
