package io.github.comprehensivejason.voucher

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  /**
   * Opened over a blocked app, Back goes home: the blocked app sits right
   * under the blocked screen (it isn't sent home first, ADR 0012), so
   * finishing Voucher would hand it back. Off when Voucher is opened any
   * other way.
   */
  private val backHome = object : OnBackPressedCallback(false) {
    override fun handleOnBackPressed() {
      startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Voucher is dark only, so the system bars always get light icons.
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
    // Added after Tauri's own, so it's asked first.
    onBackPressedDispatcher.addCallback(this, backHome)
    remember(intent)
    EnforcerService.start(this)
  }

  // Left (home, or a torn Voucher opening the app): opened again from its
  // icon, Back is Voucher's own once more.
  override fun onStop() {
    super.onStop()
    backHome.isEnabled = false
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    remember(intent)
  }

  /** A screen asked for by the blocked-app watcher; the interface picks it up when it becomes visible. */
  private fun remember(intent: Intent?) {
    val route = intent?.getStringExtra("route")
    route?.let { Store.setPendingRoute(this, it) }
    backHome.isEnabled = route?.startsWith("/blocked") == true
    // `--ez pinWidget true` asks the launcher to add Voucher's widget (it asks the user first).
    if (intent?.getBooleanExtra("pinWidget", false) == true) {
      val manager = android.appwidget.AppWidgetManager.getInstance(this)
      if (manager.isRequestPinAppWidgetSupported) {
        manager.requestPinAppWidget(android.content.ComponentName(this, VoucherWidget::class.java), null, null)
      }
    }
  }
}
