package io.github.comprehensivejason.voucher

import android.app.Activity
import android.content.Intent
import android.os.Handler
import android.os.Looper

/**
 * Brief fullscreen task used when Voucher itself is open in split screen
 * alongside a blocked app. Opening a separate-affinity fullscreen task
 * dismisses the split without destroying [MainActivity] (which would tear down
 * Tauri's runtime) or pressing Home (which lets video apps enter
 * picture-in-picture); it then hands off to [MainActivity] fullscreen. Where
 * even this opens in a window (desktop windowing, DeX), it hands off at once:
 * the blocked screen then shows in Voucher's window, and the service stops
 * hopping after two tries (see [Windows.decide]).
 */
class SplitExitActivity : Activity() {
    private val main = Handler(Looper.getMainLooper())
    private var handedOff = false

    override fun onResume() {
        super.onResume()
        // Opened in a window anyway: nothing to wait for. Otherwise wait until
        // this screen has finished opening, which is when the split has ended:
        // MainActivity opened sooner goes back into its old half (seen on a
        // slow emulator after a fixed 120 ms). In case no animation runs, not
        // longer than FALLBACK_MS.
        main.postDelayed({ handOff() }, if (isInMultiWindowMode) 0 else FALLBACK_MS)
    }

    /** Asked again while still open (it is single-task): hand off the latest route. */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
    }

    override fun onEnterAnimationComplete() {
        super.onEnterAnimationComplete()
        if (!isInMultiWindowMode) handOff()
    }

    private fun handOff() {
        if (handedOff) return
        handedOff = true
        main.removeCallbacksAndMessages(null)
        val route = intent.getStringExtra("route")
        if (route != null) Store.setPendingRoute(this, route)
        startActivity(
            Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
                .apply { if (route != null) putExtra("route", route) },
        )
        finish()
    }

    override fun onDestroy() {
        main.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    private companion object {
        const val FALLBACK_MS = 1_500L
    }
}
