package io.github.comprehensivejason.voucher

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.hardware.display.DisplayManager
import android.os.Handler
import android.text.TextUtils
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.view.WindowManager.LayoutParams
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

/**
 * One touchable cover per external display. An accessibility overlay leaves
 * the windows under it visible to the service, so it can tell when to let go.
 * All calls, including display removal, run on the service's main looper.
 */
internal class DisplayCovers(
    private val service: AccessibilityService,
    private val open: (String, String) -> Unit,
) : DisplayManager.DisplayListener {
    private val displays = service.getSystemService(DisplayManager::class.java)
    private val views = mutableMapOf<Int, View>()
    private var previous = emptyMap<Int, Windows.Overlay>()

    fun start(main: Handler) = displays.registerDisplayListener(this, main)

    fun stop() {
        displays.unregisterDisplayListener(this)
        views.keys.toList().forEach(::remove)
        previous = emptyMap()
    }

    override fun onDisplayAdded(displayId: Int) {}
    override fun onDisplayChanged(displayId: Int) {}
    override fun onDisplayRemoved(displayId: Int) {
        remove(displayId)
        previous = previous - displayId
    }

    fun update(windows: Map<Int, List<Windows.Entry>>, blocked: Set<String>, home: String?, secondaryHome: String?) {
        val next = Windows.overlays(previous, windows, blocked, service.packageName, home, secondaryHome)
        for (id in views.keys - next.keys) remove(id)
        for ((id, overlay) in next) {
            if (overlay.count) Store.countAttempt(service, Enforcer.tickless(service, Store.lastStatus(service)), overlay.pkg)
            if (previous[id]?.pkg == overlay.pkg && id in views) continue
            remove(id)
            val display = displays.getDisplay(id) ?: continue
            // A display can disappear between the window list and addView.
            try {
                val context = service.createDisplayContext(display)
                    .createWindowContext(LayoutParams.TYPE_ACCESSIBILITY_OVERLAY, null)
                val view = cover(context, overlay.pkg)
                val params = LayoutParams(
                    LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT, LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                    LayoutParams.FLAG_LAYOUT_IN_SCREEN, PixelFormat.OPAQUE,
                ).apply {
                    setFitInsetsTypes(0)
                    layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                }
                context.getSystemService(WindowManager::class.java).addView(view, params)
                views[id] = view
            } catch (e: WindowManager.InvalidDisplayException) {
                Log.w("Voucher", "Display $id went away", e)
            } catch (e: WindowManager.BadTokenException) {
                Log.w("Voucher", "Cannot cover display $id", e)
            }
        }
        previous = next
    }

    private fun remove(id: Int) {
        val view = views.remove(id) ?: return
        try {
            view.context.getSystemService(WindowManager::class.java).removeViewImmediate(view)
        } catch (_: IllegalArgumentException) {
            // Android already detached the view with the display.
        }
    }

    private fun cover(context: Context, pkg: String): View {
        val label = service.appLabel(pkg)
        val gap = (16 * context.resources.displayMetrics.density).toInt()
        return LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            isClickable = true
            setPadding(gap, gap, gap, gap)
            setBackgroundColor(VoucherColors.GROUND)
            addView(TextView(context).apply {
                text = "$label is paused"
                textSize = 28f
                setTypeface(typeface, Typeface.BOLD)
                setTextColor(VoucherColors.INK)
                gravity = Gravity.CENTER
                maxLines = 2
                ellipsize = TextUtils.TruncateAt.END
            })
            addView(TextView(context).apply {
                text = "Open Voucher on this phone or tablet to see why."
                textSize = 18f
                setTextColor(VoucherColors.MUTED)
                gravity = Gravity.CENTER
                setPadding(0, gap / 2, 0, gap)
            })
            addView(Button(context).apply {
                text = "Open Voucher"
                isAllCaps = false
                backgroundTintList = ColorStateList.valueOf(VoucherColors.VOUCHER)
                setTextColor(VoucherColors.VOUCHER_ON)
                setOnClickListener { open(pkg, label) }
            }, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
        }
    }
}

internal fun Context.appLabel(pkg: String): String = runCatching {
    packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString()
}.getOrDefault(pkg)
