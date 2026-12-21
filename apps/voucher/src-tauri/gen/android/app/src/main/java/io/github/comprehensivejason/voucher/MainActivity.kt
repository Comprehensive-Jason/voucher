package io.github.comprehensivejason.voucher

import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // Voucher is dark only, so the system bars always get light icons.
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
    holdUpright()
    // Recreated (after Android stopped Voucher in the background, say) or
    // reopened from Recents, the intent is the one that first opened it,
    // maybe a block long since left.
    if (savedInstanceState == null && (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) remember(intent)
    EnforcerService.start(this)
    current = java.lang.ref.WeakReference(this)
  }

  override fun onDestroy() {
    if (current?.get() === this) current = null
    super.onDestroy()
  }

  /** A foldable opened or closed is a different screen, so the choice is made again. */
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    holdUpright()
  }

  /**
   * Phones stay upright: on its side a phone is too short for any of Voucher's
   * pages. Tablets turn freely. The whole screen decides, not Voucher's
   * window, so a narrow split-screen window on a tablet isn't taken for a phone.
   */
  private fun holdUpright() {
    val screen = windowManager.maximumWindowMetrics.bounds
    val shortSideDp = minOf(screen.width(), screen.height()) / resources.displayMetrics.density
    val wanted = if (shortSideDp < TABLET_DP) ActivityInfo.SCREEN_ORIENTATION_PORTRAIT else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    if (requestedOrientation != wanted) requestedOrientation = wanted
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    remember(intent)
  }

  /** Home, Recents, or another app: a blocked or locked screen showing now is done (see [Store.LEFT]). */
  override fun onUserLeaveHint() {
    super.onUserLeaveHint()
    Store.setPendingRoute(this, Store.LEFT)
  }

  /**
   * A screen asked for by the blocked-app watcher or a notification; the
   * interface picks it up when it becomes visible. Opened without one (its
   * icon, the widget, the status notification), Voucher shows its own
   * screens, not a blocked screen left from before.
   */
  private fun remember(intent: Intent?) {
    Store.setPendingRoute(this, intent?.getStringExtra("route") ?: Store.LEFT)
    // `--ez pinWidget true` asks the launcher to add Voucher's widget (it asks the user first).
    if (intent?.getBooleanExtra("pinWidget", false) == true) {
      val manager = android.appwidget.AppWidgetManager.getInstance(this)
      if (manager.isRequestPinAppWidgetSupported) {
        manager.requestPinAppWidget(android.content.ComponentName(this, VoucherWidget::class.java), null, null)
      }
    }
  }

  companion object {
    /** The shortest side Android counts as a tablet's, in dp. */
    private const val TABLET_DP = 600

    @Volatile private var current: java.lang.ref.WeakReference<MainActivity>? = null

    /** Whether Voucher's activity is currently in split screen or a floating window. */
    fun isInMultiWindow(): Boolean =
      current?.get()?.let { !it.isDestroyed && it.isInMultiWindowMode } == true
  }
}
