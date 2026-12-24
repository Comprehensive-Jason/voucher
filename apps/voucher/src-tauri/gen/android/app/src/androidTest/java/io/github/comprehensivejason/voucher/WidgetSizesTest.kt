package io.github.comprehensivejason.voucher

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.ProgressBar
import android.widget.RemoteViews
import android.widget.TextView
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONObject
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt

/**
 * Draws the home-screen widget at every size a launcher can give it (40 to
 * 520 dp wide, 40 to 1000 tall, as voucher_widget.xml allows: strips under
 * 110 dp on either side, and down to 32 dp for launchers that ignore its
 * least), in each state,
 * laid out for that exact size as launchers that report sizes get it. Fails on
 * any size where content spills out of the widget, text other than a source's
 * name is cut short, or a blank band is taller than [MAX_GAP_DP] (see [holey]).
 *
 * Run on an emulator or phone:
 *   ./gradlew :app:connectedX86_64DebugAndroidTest
 * or only the tablet sizes, with the APKs installed:
 *   adb shell am instrument -w -e sizes tall -e class io.github.comprehensivejason.voucher.WidgetSizesTest \
 *     io.github.comprehensivejason.voucher.test/androidx.test.runner.AndroidJUnitRunner
 * It also saves contact sheets to the app's external files folder
 * (Android/data/io.github.comprehensivejason.voucher/files/widget-sizes) to look at.
 */
@RunWith(AndroidJUnit4::class)
class WidgetSizesTest {
    private val ctx = InstrumentationRegistry.getInstrumentation().targetContext
    private val density = ctx.resources.displayMetrics.density

    private fun status(bank: Int, limit: Int = 24, sources: Int = 8, goal: Int = 12, earned: Int = 5, streak: Int = 4) = JSONObject("""{
        "bank": $bank,
        "settings": {"bank_limit": $limit, "time_zone": "America/Los_Angeles"},
        "today": {"earned": $earned, "goal": $goal, "streak": $streak, "sources": [
            {"id": "tasks", "name": "Tasks", "on": ${sources > 0}, "progress": 22, "every": 30, "kind": "tasks", "earned": 3},
            {"id": "obsidian", "name": "Obsidian", "on": ${sources > 1}, "progress": 12, "every": 30, "kind": "minutes", "earned": 1},
            {"id": "reading", "name": "Reading", "on": ${sources > 2}, "progress": 5, "every": 30, "kind": "minutes", "earned": 0},
            {"id": "steps", "name": "Steps", "on": ${sources > 3}, "progress": 900, "every": 3000, "kind": "steps", "earned": 12},
            {"id": "workout", "name": "Workout", "on": ${sources > 4}, "progress": 3, "every": 30, "kind": "minutes", "earned": 2},
            {"id": "anki", "name": "Anki", "on": ${sources > 5}, "progress": 2, "every": 30, "kind": "minutes", "earned": 0},
            {"id": "duolingo", "name": "Duolingo", "on": ${sources > 6}, "progress": 1, "every": 30, "kind": "minutes", "earned": 1},
            {"id": "music", "name": "Practice", "on": ${sources > 7}, "progress": 0, "every": 30, "kind": "minutes", "earned": 0},
            {"id": "journal", "name": "Journal", "on": ${sources > 8}, "progress": 0, "every": 30, "kind": "minutes", "earned": 0},
            {"id": "sleep", "name": "Sleep", "on": ${sources > 9}, "progress": 0, "every": 30, "kind": "minutes", "earned": 0}
        ]}
    }""")

    private val now get() = System.currentTimeMillis() / 1000

    init {
        // A week for the chart, and no fetch from a Ledger the emulator may know.
        val today = java.time.LocalDate.of(2026, 12, 6)
        Week.cached = listOf(12 to 10, 9 to 8, 14 to 12, 6 to 5, 11 to 9, 15 to 13, 5 to 2)
            .mapIndexed { i, (e, s) -> Week.Day(today.minusDays(6L - i), e, s) }
        Week.fetchedAt = Long.MAX_VALUE / 2
    }
    private val states = linkedMapOf(
        "locked" to Decision(status(7), null, false, false, "2026-12-06", "07:00"),
        "running" to Decision(status(6), now + 540, false, false, "2026-12-06", "07:00"),
        "curfew" to Decision(status(7), null, true, false, "2026-12-06", "07:00"),
        "full" to Decision(status(24), null, false, false, "2026-12-06", "07:00"),
        "empty" to Decision(status(0), null, false, false, "2026-12-06", "07:00"),
        "sparse" to Decision(status(5, 12, 1), null, false, false, "2026-12-06", "07:00"),
        "few" to Decision(status(7, 24, 2), null, false, false, "2026-12-06", "07:00"),
        "four" to Decision(status(7, 24, 4), null, false, false, "2026-12-06", "07:00"),
        "many" to Decision(status(7, 24, 10), null, false, false, "2026-12-06", "07:00"),
        // The most segments: two rows of 15, or the ring where they'd be slivers.
        "goal-30" to Decision(status(2, 24, 8, goal = 30, earned = 24), null, false, false, "2026-12-06", "07:00"),
        // Past the segments (Counterfoil allows up to 100): the ring at every width.
        "goal-40" to Decision(status(7, 24, 8, goal = 40, earned = 30), null, false, false, "2026-12-06", "07:00"),
        // Connected, before the first week arrives: the chart keeps its place, blank.
        "cold" to Decision(status(7), null, false, false, "2026-12-06", "07:00"),
        // An empty Bank whose next Voucher is over 100 minutes away: the longest words a narrow body takes.
        "empty-far" to Decision(status(0).apply {
            val sources = getJSONObject("today").getJSONArray("sources")
            for (i in 0 until sources.length()) sources.getJSONObject(i).put("every", 150)
        }, null, false, false, "2026-12-06", "07:00"),
        // A three-digit streak of the widest digits: the longest a strip's flame has to hold.
        "streak-400" to Decision(status(7, streak = 400), null, false, false, "2026-12-06", "07:00"),
        "not-connected" to Decision(null, null, false, false, "2026-12-06", "07:00"),
    )

    private fun pick(d: Decision, w: Float, h: Float) = VoucherWidget.fitFor(w, h, VoucherWidget.sourcesIn(d))

    private fun weekOf(d: Decision) = if (d === states["cold"]) emptyList() else Week.cached

    private fun render(d: Decision, w: Int, h: Int): View {
        var view: View? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val v = VoucherWidget.build(ctx, d, pick(d, w.toFloat(), h.toFloat()), weekOf(d)).apply(ctx, FrameLayout(ctx))
            val wp = (w * density).roundToInt(); val hp = (h * density).roundToInt()
            v.measure(View.MeasureSpec.makeMeasureSpec(wp, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(hp, View.MeasureSpec.EXACTLY))
            v.layout(0, 0, wp, hp)
            view = v
        }
        return view!!
    }

    /** What a person sees: text, cells, bars, and the button, in widget pixels. */
    private fun marks(root: View): List<RectF> {
        val out = mutableListOf<RectF>()
        fun walk(v: View, x: Float, y: Float) {
            if (v.visibility != View.VISIBLE) return
            val left = x + v.left; val top = y + v.top
            when {
                // A Voucher, a gridline: drawn shapes count as marks.
                v !== root && v.background != null && v !is TextView -> out += RectF(left, top, left + v.width, top + v.height)
                v is TextView && v.background != null -> out += RectF(left, top, left + v.width, top + v.height)
                v is TextView -> if (v.text.isNotEmpty() && v.layout != null) {
                    val tw = (0 until v.layout.lineCount).maxOf { v.layout.getLineMax(it) }
                    val tl = left + v.paddingLeft + (0 until v.layout.lineCount).minOf { v.layout.getLineLeft(it) }
                    out += RectF(tl, top + v.paddingTop, tl + tw, top + v.paddingTop + v.layout.height)
                }
                v is ImageView || v is ProgressBar -> out += RectF(left, top, left + v.width, top + v.height)
                // The week is one block between its gridlines, bars or none (a blank chart).
                v.id == R.id.chart -> out += RectF(left, top, left + v.width, top + v.height)
                v is ViewGroup -> for (i in 0 until v.childCount) walk(v.getChildAt(i), left, top)
            }
        }
        walk(root, -root.left.toFloat(), -root.top.toFloat())
        return out
    }

    /** [spill] is content outside the widget; [cut] is text other than a source's
     *  name cut short with an ellipsis. Both fail the test. */
    private data class Check(val gapDp: Float, val spill: String?, val cut: String?)

    /** The tallest blank band in either half of the widget, and anything that spills or is cut short. */
    private fun check(root: View, columns: Int): Check {
        val m = marks(root)
        val top = root.paddingTop.toFloat(); val bottom = (root.height - root.paddingBottom).toFloat()
        var gap = 0f
        val halves = if (columns == 2) listOf(0f to root.width / 2f, root.width / 2f to root.width.toFloat()) else listOf(0f to root.width.toFloat())
        for ((x0, x1) in halves) {
            val ys = m.filter { it.right > x0 && it.left < x1 }.map { it.top to it.bottom }.sortedBy { it.first }
            var reach = top
            for ((t, b) in ys) { gap = maxOf(gap, t - reach); reach = maxOf(reach, b) }
            gap = maxOf(gap, bottom - reach)
        }
        val spill = m.firstOrNull { it.bottom > root.height - root.paddingBottom + 1 || it.right > root.width - root.paddingRight + 1 }
        var cut: String? = null
        // Text or a bar cut off by a part it sits in, short of the widget's edge:
        // each view's box against the boxes of everything around it.
        var clipped: String? = null
        fun clip(v: View, x: Float, y: Float, box: RectF) {
            if (v.visibility != View.VISIBLE) return
            val l = x + v.left; val t = y + v.top
            val me = RectF(l, t, l + v.width, t + v.height)
            if (clipped == null && (v is TextView || v is ProgressBar) && v.width > 0 &&
                (me.bottom > box.bottom + 1 || me.right > box.right + 1 || me.top < box.top - 1 || me.left < box.left - 1)) {
                clipped = "clips ${(v as? TextView)?.text ?: ctx.resources.getResourceEntryName(v.id)}"
            }
            if (v is ViewGroup) {
                // Layouts clip their children at their padding.
                val pad = if (v.clipToPadding) RectF(l + v.paddingLeft, t + v.paddingTop, me.right - v.paddingRight, me.bottom - v.paddingBottom) else me
                val inner = RectF(maxOf(box.left, pad.left), maxOf(box.top, pad.top), minOf(box.right, pad.right), minOf(box.bottom, pad.bottom))
                for (i in 0 until v.childCount) clip(v.getChildAt(i), l, t, inner)
            }
        }
        clip(root, -root.left.toFloat(), -root.top.toFloat(), RectF(0f, 0f, root.width.toFloat(), root.height.toFloat()))
        fun walk(v: View) {
            if (v.visibility != View.VISIBLE) return
            // A source's name may end in an ellipsis; nothing else may be cut.
            val name = if (v.id != View.NO_ID) ctx.resources.getResourceEntryName(v.id) else ""
            if (v is TextView && v.layout != null && v.text.isNotEmpty() && !(name.startsWith("src") && name.endsWith("_name"))) {
                val l = v.layout
                if ((0 until l.lineCount).any { l.getEllipsisCount(it) > 0 } || (l.lineCount > 1 && l.height > v.height - v.paddingTop - v.paddingBottom + 1)) cut = "cut: \"${v.text}\""
            }
            if (v is ViewGroup) for (i in 0 until v.childCount) walk(v.getChildAt(i))
        }
        walk(root)
        return Check(gap / density, spill?.let { "spills to ${(it.right / density).roundToInt()}x${(it.bottom / density).roundToInt()}dp" } ?: clipped, cut)
    }

    /** A blank band too tall to read as breathing room: over [MAX_GAP_DP], or
     *  [MAX_GAP_SHARE] of a tablet's taller widget. With one source or no
     *  Ledger there's little to show, and a column over [MAX_RATIO] times as tall
     *  as it is wide has more height than anything in it can use, so only
     *  spills count there; the tall narrow column is made for that height. */
    private fun holey(c: Check, state: String, w: Int, h: Int, f: VoucherWidget.Companion.Fit) =
        c.gapDp > maxOf(MAX_GAP_DP, MAX_GAP_SHARE * h) && state !in SPARSE && (h <= MAX_RATIO * w || f.layout == R.layout.widget_column_tall)

    private fun bitmap(v: View): Bitmap {
        val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { v.draw(Canvas(b)) }
        return b
    }

    private fun name(f: VoucherWidget.Companion.Fit) = ctx.resources.getResourceEntryName(f.layout).removePrefix("widget_") +
        if (f.strip) " r${f.ring.toInt()} ${if (f.goal) "g" else ""}${if (f.streak) "f" else ""}s${f.sources}"
        else " t${f.ticket.height.toInt()} s${f.sources}${if (f.names) "n" else if (f.counts) "c" else ""}${if (f.chart != 0f) " chart" else ""}"

    /** Side and split have two columns, and a blank in either one shows. */
    private fun columns(f: VoucherWidget.Companion.Fit) = if (f.layout == R.layout.widget_side || f.layout == R.layout.widget_split) 2 else 1

    @Test
    fun androidTakesEverySize() {
        // RemoteViews refuses more than 16 sizes; this is the call updateAll makes
        // for a launcher that doesn't report a widget's sizes.
        RemoteViews(VoucherWidget.FALLBACK.associateWith { VoucherWidget.build(ctx, states.getValue("locked"), VoucherWidget.fitFor(it.width, it.height)) })
    }

    /** After a restart a launcher shows the provider's initial layout as it is,
     *  with nothing filled in, until Voucher first draws the widget. It has to
     *  look finished on its own: dim everywhere, with no white boxes, and its
     *  mark whole at every size. */
    @Test
    fun loadingLooksFinishedAtEverySize() {
        val info = AppWidgetManager.getInstance(ctx).installedProviders.single { it.provider == ComponentName(ctx, VoucherWidget::class.java) }
        for ((w, h) in listOf(32 to 32, 40 to 40, 40 to 600, 400 to 40, 110 to 110, 270 to 230, 520 to 1000)) {
            var view: View? = null
            InstrumentationRegistry.getInstrumentation().runOnMainSync {
                val v = RemoteViews(ctx.packageName, info.initialLayout).apply(ctx, FrameLayout(ctx))
                val wp = (w * density).roundToInt(); val hp = (h * density).roundToInt()
                v.measure(View.MeasureSpec.makeMeasureSpec(wp, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(hp, View.MeasureSpec.EXACTLY))
                v.layout(0, 0, wp, hp)
                view = v
            }
            val b = bitmap(view!!)
            val px = IntArray(b.width * b.height).also { b.getPixels(it, 0, b.width, 0, 0, b.width, b.height) }
            var bright = false
            var left = b.width; var right = -1; var top = b.height; var bottom = -1
            var last = 0; var lum = 0f  // most pixels match the one before, so luminance is worked out only on a change
            for (i in px.indices) {
                val c = px[i]
                if (Color.alpha(c) < 255) continue
                if (c != last) { last = c; lum = Color.luminance(c) }
                if (lum > 0.1f) bright = true
                if (lum > 0.03f) {
                    val x = i % b.width; val y = i / b.width
                    left = minOf(left, x); right = maxOf(right, x); top = minOf(top, y); bottom = maxOf(bottom, y)
                }
            }
            assertTrue("${w}x$h has something bright", !bright)
            // The V mark (22 of its 24 across, 14 of its 22 down) in the 8 dp padding, 44 dp at most: a cut one measures short.
            val side = minOf(44, w - 16, h - 16) * density
            val wide = right - left + 1; val high = bottom - top + 1
            assertTrue("${w}x$h: the mark is ${wide}x$high px of a $side px square", abs(wide - side * 22 / 24) <= 3 && abs(high - side * 14 / 22) <= 3)
            assertTrue("${w}x$h: the mark is off center", abs(left - (b.width - 1 - right)) <= 2 && abs(top - (b.height - 1 - bottom)) <= 2)
        }
    }

    /** A launcher applies an update onto the views of the last one when the
     *  layout is the same, so nothing one state sets may stick in the next. */
    @Test
    fun connectingRepaintsTheBlankWidget() {
        val fit = VoucherWidget.fitFor(180f, 340f, 8)
        assertTrue("this size shows names", fit.names)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val blank = VoucherWidget.build(ctx, states.getValue("not-connected"), fit).apply(ctx, FrameLayout(ctx))
            VoucherWidget.build(ctx, states.getValue("locked"), fit).reapply(ctx, blank)
            val gold = VoucherColors.GOAL
            assertTrue("star stays grey", blank.findViewById<ImageView>(R.id.star).imageTintList?.defaultColor == gold)
            assertTrue("flame stays grey", blank.findViewById<ImageView>(R.id.flame).imageTintList?.defaultColor == gold)
            assertTrue("streak stays faint", blank.findViewById<TextView>(R.id.streak).currentTextColor == gold)
            assertTrue("a source's name stays hidden", blank.findViewById<TextView>(R.id.src0_name).visibility == View.VISIBLE)
            // And back: disconnecting greys it all again and hides the names.
            VoucherWidget.build(ctx, states.getValue("not-connected"), fit).reapply(ctx, blank)
            val grey = VoucherColors.LINE_STRONG
            assertTrue("star stays gold", blank.findViewById<ImageView>(R.id.star).imageTintList?.defaultColor == grey)
            assertTrue("a source's name stays shown", blank.findViewById<TextView>(R.id.src0_name).visibility == View.INVISIBLE)
            assertTrue("a source's description stays", blank.findViewById<View>(R.id.src0).contentDescription == null)
        }
        // Where the goal is a ring: connecting shows the count, and a Daily goal
        // of 0 brings the star back rather than leaving the last ring.
        val narrow = VoucherWidget.fitFor(110f, 170f, 8)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val v = VoucherWidget.build(ctx, states.getValue("not-connected"), narrow).apply(ctx, FrameLayout(ctx))
            assertTrue("no ring at 110 wide", v.findViewById<View>(R.id.goalring).visibility == View.VISIBLE)
            assertTrue("a count while blank", v.findViewById<View>(R.id.goalcount).visibility != View.VISIBLE)
            VoucherWidget.build(ctx, states.getValue("locked"), narrow).reapply(ctx, v)
            assertTrue("no count once connected", v.findViewById<View>(R.id.goalcount).visibility == View.VISIBLE)
            VoucherWidget.build(ctx, Decision(status(7, goal = 0), null, false, false, "2026-12-06", "07:00"), narrow).reapply(ctx, v)
            assertTrue("the last ring stays at goal 0", v.findViewById<View>(R.id.goalring).visibility != View.VISIBLE)
            assertTrue("the star stays hidden at goal 0", v.findViewById<View>(R.id.star).visibility == View.VISIBLE)
        }
    }

    /** A strip's streak shows from STREAK_AFTER sources, and connecting
     *  repaints its flame and count: a launcher may apply the update onto
     *  the not-connected views. */
    @Test
    fun stripStreakRepaints() {
        val tall = VoucherWidget.fitFor(48f, 600f, 8)
        assertTrue("48x600 shows the streak", tall.streak && tall.sources == 8)
        assertTrue("400x48 shows the streak", VoucherWidget.fitFor(400f, 48f, 8).streak)
        assertTrue("no streak on a token", !VoucherWidget.fitFor(60f, 40f, 8).streak)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val v = VoucherWidget.build(ctx, states.getValue("not-connected"), tall).apply(ctx, FrameLayout(ctx))
            assertTrue("a dash while blank", v.findViewById<TextView>(R.id.streak).text == "–")
            VoucherWidget.build(ctx, states.getValue("locked"), tall).reapply(ctx, v)
            assertTrue("the count once connected", v.findViewById<TextView>(R.id.streak).text == "4")
            assertTrue("the flame turns gold", v.findViewById<ImageView>(R.id.flame).imageTintList?.defaultColor == VoucherColors.GOAL)
            assertTrue("the count turns gold", v.findViewById<TextView>(R.id.streak).currentTextColor == VoucherColors.GOAL)
        }
    }

    /** Growing taller never loses a source, past the tall column's switch
     *  too, and once the tall column takes over it keeps it. */
    @Test
    fun tallerNeverDropsASource() {
        for (w in 110..221) for (have in 0..10) {
            var last: VoucherWidget.Companion.Fit? = null
            for (h in 460..1000) {
                val f = VoucherWidget.fitFor(w.toFloat(), h.toFloat(), have)
                val was = last
                if (was != null) {
                    assertTrue("${w}x$h with $have sources shows ${f.sources}, ${was.sources} a dp shorter", f.sources >= was.sources)
                    assertTrue("${w}x$h with $have sources leaves the tall column", was.layout != R.layout.widget_column_tall || f.layout == R.layout.widget_column_tall)
                }
                last = f
            }
        }
    }

    /** Growing taller never turns a badge's count or a source's name off,
     *  and never loses a source, at any width. */
    @Test
    fun tallerNeverTurnsCountsOff() {
        for (w in 110..520) for (have in 0..10) {
            var last: VoucherWidget.Companion.Fit? = null
            for (h in 110..1000) {
                val f = VoucherWidget.fitFor(w.toFloat(), h.toFloat(), have)
                val was = last
                if (was != null) {
                    assertTrue("${w}x$h with $have sources turns counts off", !was.counts || f.counts)
                    assertTrue("${w}x$h with $have sources turns names off", !was.names || f.names)
                    assertTrue("${w}x$h with $have sources shows ${f.sources}, ${was.sources} a dp shorter", f.sources >= was.sources)
                }
                last = f
            }
        }
    }

    /** Where a narrow body holds only the arrow, the stub takes at least 36 dp
     *  for the Bank's count; with the countdown the body keeps its share, and
     *  a launcher applying one state onto the other resizes the stub each time. */
    @Test
    fun stubWidensForTheArrowAlone() {
        val fit = VoucherWidget.fitFor(110f, 230f, 8)
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            fun stub(v: View): Float {
                val wp = (110 * density).roundToInt(); val hp = (230 * density).roundToInt()
                v.measure(View.MeasureSpec.makeMeasureSpec(wp, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(hp, View.MeasureSpec.EXACTLY))
                v.layout(0, 0, wp, hp)
                return v.findViewById<View>(R.id.stub).width / density
            }
            val v = VoucherWidget.build(ctx, states.getValue("locked"), fit, Week.cached).apply(ctx, FrameLayout(ctx))
            val wide = stub(v)
            assertTrue("locked stub is $wide dp, under 36", wide >= 35.5f)
            VoucherWidget.build(ctx, states.getValue("running"), fit, Week.cached).reapply(ctx, v)
            val running = stub(v)
            assertTrue("running stub is $running dp, not narrower than locked's $wide", running < wide - 4)
            VoucherWidget.build(ctx, states.getValue("locked"), fit, Week.cached).reapply(ctx, v)
            assertTrue("locked again, the stub stays at ${stub(v)} dp", kotlin.math.abs(stub(v) - wide) < 0.5f)
        }
    }

    /** The tear line runs through every Voucher in the stack, in every layout
     *  that draws one: a hole in the front Voucher's notch once there's one
     *  behind it, and in the next one's notch once there are two, also after
     *  a launcher applies one Bank onto another. */
    @Test
    fun holesRunThroughTheStack() {
        val seen = mutableSetOf<Int>()
        for ((w, h) in listOf(110 to 110, 180 to 340, 110 to 700, 420 to 110, 350 to 230)) {
            val f = VoucherWidget.fitFor(w.toFloat(), h.toFloat(), 8)
            seen += f.layout
            fun rv(bank: Int) = VoucherWidget.build(ctx, Decision(status(bank), null, false, false, "2026-12-06", "07:00"), f, Week.cached)
            lateinit var v: View
            InstrumentationRegistry.getInstrumentation().runOnMainSync { v = rv(3).apply(ctx, FrameLayout(ctx)) }
            for (bank in listOf(3, 1, 2, 0, 3)) {
                InstrumentationRegistry.getInstrumentation().runOnMainSync {
                    rv(bank).reapply(ctx, v)
                    val wp = (w * density).roundToInt(); val hp = (h * density).roundToInt()
                    v.measure(View.MeasureSpec.makeMeasureSpec(wp, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(hp, View.MeasureSpec.EXACTLY))
                    v.layout(0, 0, wp, hp)
                }
                val b = bitmap(v)
                for ((hole, needs) in listOf(R.id.hole1 to 2, R.id.hole2 to 3)) {
                    val at = v.findViewById<View>(hole)
                    val name = "${w}x$h, Bank $bank, ${ctx.resources.getResourceEntryName(hole)}"
                    assertTrue(name, shown(at, v) == (bank >= needs))
                    if (bank < needs) continue
                    val o = origin(at, v)
                    val x = (o.x + at.width / 2f).toInt(); val y = (o.y + at.height / 2f).toInt()
                    assertTrue("$name isn't the widget's color", b.getPixel(x, y) == VoucherColors.SURFACE)
                    val beside = b.getPixel(x - (2.5f * density).toInt(), y)
                    assertTrue("$name has no Voucher round it", beside != VoucherColors.SURFACE && beside != VoucherColors.VOUCHER)
                }
            }
        }
        assertTrue("every layout with a stack", seen == setOf(R.layout.widget_column, R.layout.widget_column_tall, R.layout.widget_side, R.layout.widget_split))
    }

    /** The tear line keeps one rhythm at every size with a stack: dashes
     *  4 to 5.4 dp apart (give or take a pixel), as far below the hole in the top notch as they are
     *  apart, and a gap 1 dp shorter at each notch, so a taller Voucher gets
     *  more dashes rather than wider gaps. */
    @Test
    fun dashesKeepTheirSpacing() {
        // A full Bank, so the hole in the top notch shows.
        val d = Decision(status(7), null, false, false, "2026-12-06", "07:00")
        val problems = mutableListOf<String>()
        val counts = mutableSetOf<Int>()
        for ((w, h) in SIZES) {
            val f = pick(d, w.toFloat(), h.toFloat())
            if (f.strip) continue
            val v = render(d, w, h)
            fun top(x: View) = origin(x, v).y / density
            fun bottom(x: View) = (origin(x, v).y + x.height) / density
            fun top(id: Int) = top(v.findViewById<View>(id))
            fun bottom(id: Int) = bottom(v.findViewById<View>(id))
            val dashes = (0 until 15).map { v.findViewById<View>(ctx.resources.getIdentifier("dash$it", "id", ctx.packageName)) }.filter { shown(it, v) }
            counts += dashes.size
            // Measured edges, and a slack of two pixels: dp sizes round to whole
            // pixels, and LinearLayout gives the weighted spacers their spare
            // pixels unevenly.
            val slack = maxOf(0.8f, 2.1f / density)
            val apart = dashes.zipWithNext { a, b -> top(b) - bottom(a) }
            val name = "${w}x$h (${name(f)}, ${dashes.size} dashes)"
            if (apart.any { it < 4f - slack || it > 5.4f + slack }) problems += "$name: dashes ${apart.map { (it * 10).roundToInt() / 10f }} dp apart"
            val atTop = top(dashes.first()) - bottom(R.id.notch_top)
            val atBottom = top(R.id.notch_bottom) - bottom(dashes.last())
            if (atTop < 3f - slack || atTop > 4.4f + slack || kotlin.math.abs(atTop - atBottom) > slack) problems += "$name: $atTop and $atBottom dp at the notches"
            val fromHole = top(dashes.first()) - bottom(R.id.hole1)
            if (apart.isNotEmpty() && kotlin.math.abs(fromHole - apart.average().toFloat()) > slack) problems += "$name: first dash $fromHole dp below the hole, the rest ${apart.average()} apart"
        }
        assertTrue("one size of dash count for every Voucher: $counts", counts.size > 5)
        assertTrue("${problems.size} sizes space their dashes wrong:\n" + problems.take(40).joinToString("\n"), problems.isEmpty())
    }

    /** Rows the size reserves beyond the person's sources are as tall as a
     *  filled one, and bare rows no taller than the 9 dp [VoucherWidget.fitFor]
     *  budgets, drawn fresh and after a launcher switches between a bare, a
     *  counted, and a named size. Badges count only where the size allows it. */
    @Test
    fun blankRowsKeepTheirHeight() {
        val sizes = listOf(110 to 200, 110 to 300, 180 to 300, 110 to 200)
        for (state in listOf("sparse", "few", "not-connected")) {
            val d = states.getValue(state)
            var v: View? = null
            for ((step, size) in sizes.withIndex()) {
                val (w, h) = size
                val f = pick(d, w.toFloat(), h.toFloat())
                InstrumentationRegistry.getInstrumentation().runOnMainSync {
                    val rv = VoucherWidget.build(ctx, d, f, weekOf(d))
                    val prev = v
                    v = if (prev != null && prev.getTag(R.id.root) == f.layout) prev.also { rv.reapply(ctx, it) }
                        else rv.apply(ctx, FrameLayout(ctx)).also { it.setTag(R.id.root, f.layout) }
                    val wp = (w * density).roundToInt(); val hp = (h * density).roundToInt()
                    v!!.measure(View.MeasureSpec.makeMeasureSpec(wp, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(hp, View.MeasureSpec.EXACTLY))
                    v!!.layout(0, 0, wp, hp)
                }
                fun row(i: Int) = v!!.findViewById<View>(ctx.resources.getIdentifier("src$i", "id", ctx.packageName))
                if (!f.counts) assertTrue("$state ${w}x$h src0 is ${row(0).height / density} dp, over 9", row(0).height <= 9 * density + 1)
                // Bare, counted, named, then bare again: Tasks, the first row in
                // both connected states, earned 3 today. Not connected, no counts.
                val badge = v!!.findViewById<TextView>(R.id.src0_badge).text.toString()
                val want = if (state == "not-connected") "" else listOf("", "3", "3", "")[step]
                assertTrue("$state ${w}x$h src0 badge reads \"$badge\", not \"$want\"", badge == want)
                if (f.counts) assertTrue("$state ${w}x$h src0 is ${row(0).height / density} dp, under 15", row(0).height >= 15 * density - 1)
                for (i in 1 until f.sources) assertTrue("$state ${w}x$h src$i is ${row(i).height / density} dp, src0 ${row(0).height / density}",
                    kotlin.math.abs(row(i).height - row(0).height) <= 1)
            }
        }
    }

    /** The Bank's count is the same size at 110 dp and up whether or not
     *  the status carries a limit to show under it. */
    @Test
    fun countIgnoresMissingLimit() {
        for ((w, h) in listOf(110 to 110, 180 to 340, 420 to 110, 250 to 230)) {
            fun countSize(limit: Int): Float {
                val d = Decision(status(7, limit), null, false, false, "2026-12-06", "07:00")
                return render(d, w, h).findViewById<TextView>(R.id.count).textSize
            }
            assertTrue("${w}x$h count grows without a limit", countSize(0) == countSize(24))
        }
    }

    /** A view's top left corner in [root]'s pixels. */
    private fun origin(v: View, root: View): android.graphics.PointF {
        var x = 0f; var y = 0f; var p = v
        while (p !== root) { x += p.left; y += p.top; p = p.parent as View }
        return android.graphics.PointF(x, y)
    }

    /** Where a one-line text's ink sits, in [root]'s pixels: tighter than its box. */
    private fun ink(t: TextView, root: View): RectF {
        val s = t.text.toString(); val b = android.graphics.Rect()
        t.paint.getTextBounds(s, 0, s.length, b)
        val o = origin(t, root)
        val x = o.x + t.totalPaddingLeft + t.layout.getLineLeft(0)
        val base = o.y + t.totalPaddingTop + t.layout.getLineBaseline(0)
        return RectF(x + b.left, base + b.top, x + b.right, base + b.bottom)
    }

    /** Visible, and so is everything it sits in up to [root]. */
    private fun shown(v: View, root: View): Boolean {
        var p = v
        while (p !== root) { if (p.visibility != View.VISIBLE) return false; p = p.parent as View }
        return true
    }

    private fun view(root: View, name: String): View? = root.findViewById(ctx.resources.getIdentifier(name, "id", ctx.packageName))

    /** The chart's numbers reach the widget's edge, as the Vouchers and the
     *  goal do, and beside the sources its day letters end where the last
     *  badge does, at every size that shows the chart under or beside them. */
    @Test
    fun chartMeetsTheEdges() {
        val problems = mutableListOf<String>()
        var checked = 0
        for (state in listOf("locked", "few", "four", "many", "goal-40")) {
            val d = states.getValue(state)
            for ((w, h) in SIZES) {
                val f = pick(d, w.toFloat(), h.toFloat())
                val split = f.layout == R.layout.widget_split
                if (f.chart == 0f || !(split || f.layout == R.layout.widget_column)) continue
                checked++
                val root = render(d, w, h)
                val numbers = (0 until 5).map { ink(view(root, "grid$it") as TextView, root) }
                val inside = if (split) root.width - root.paddingRight - numbers.maxOf { it.right } else numbers.minOf { it.left } - root.paddingLeft
                if (kotlin.math.abs(inside) > density) problems += "$state ${w}x$h (${name(f)}): numbers ${"%.1f".format(inside / density)} dp in from the edge"
                // Fewer sources than rows leave the column's foot empty.
                val last = view(root, "src${f.sources - 1}_badge")
                if (!split || last == null || !shown(last, root)) continue
                val badge = origin(last, root).y + last.height
                val letters = (0 until 7).map { view(root, "letter$it") as TextView }.filter { it.text.isNotEmpty() }
                    .maxOf { ink(it, root).bottom }
                if (kotlin.math.abs(letters - badge) > density) problems += "$state ${w}x$h (${name(f)}): day letters ${"%.1f".format((letters - badge) / density)} dp below the last badge"
            }
        }
        assertTrue("no size shows the chart", checked > 0)
        File(ctx.getExternalFilesDir(null), "chart-edges.txt").writeText(problems.joinToString("\n"))
        assertTrue("${problems.size} of $checked charts miss an edge:\n" + problems.take(60).joinToString("\n"), problems.isEmpty())
    }

    @Test
    fun everySizeFits() {
        val dir = File(ctx.getExternalFilesDir(null), "widget-sizes").apply { deleteRecursively(); mkdirs() }
        val problems = mutableListOf<String>()
        val report = StringBuilder("state,w,h,layout,gap_dp,spill,cut\n")
        // `-e sizes tall` checks only the sizes past a phone's, which is quicker.
        val tall = InstrumentationRegistry.getArguments().getString("sizes") == "tall"
        val sizes = if (tall) SIZES.filter { (w, h) -> w > 420 || h > 460 } else SIZES
        for ((state, d) in states) for ((w, h) in sizes) {
            val f = pick(d, w.toFloat(), h.toFloat())
            val c = check(render(d, w, h), columns(f))
            val layout = name(f)
            report.append("$state,$w,$h,$layout,${c.gapDp.roundToInt()},${c.spill ?: ""},${c.cut ?: ""}\n")
            if (holey(c, state, w, h, f) || c.spill != null || c.cut != null) problems += "$state ${w}x$h ($layout): gap ${c.gapDp.roundToInt()}dp ${c.spill ?: ""} ${c.cut ?: ""}"
        }
        File(dir, "report.csv").writeText(report.toString())
        for ((state, d) in states) sheet(state, d, File(dir, "$state.png"))
        assertTrue("${problems.size} sizes look wrong:\n" + problems.take(60).joinToString("\n"), problems.isEmpty())
    }

    /** Strips: tall ones 32 to 100 dp wide, flat ones 32 to 100 tall, and the
     *  small squares between. Under 40 across only the Voucher fits, and past
     *  720 tall (more than a phone's home screen) the rings spread further
     *  apart than [MAX_GAP_DP], so only spills and cut text count there. Not
     *  connected, the six blank rings spread out the same way, as four
     *  sources' do on a long strip. */
    @Test
    fun everyStripFits() {
        val dir = File(ctx.getExternalFilesDir(null), "widget-strips").apply { deleteRecursively(); mkdirs() }
        val sizes = (32..100 step 4).flatMap { a -> ((110..1000 step 30) + 1000).map { a to it } } +
            (32..100 step 4).flatMap { a -> ((110..520 step 20) + 520).map { it to a } } +
            (32..100 step 8).flatMap { a -> (32..100 step 8).map { a to it } } +
            (101..109).flatMap { a -> listOf(a to 390, 390 to a) } + SHEET_TALL + SHEET_FLAT
        val problems = mutableListOf<String>()
        for ((state, d) in states) for ((w, h) in sizes) {
            val f = pick(d, w.toFloat(), h.toFloat())
            assertTrue("$state ${w}x$h is a strip", f.strip)
            val c = stripCheck(render(d, w, h), f)
            if (stripBad(state, w, h, c)) problems += "$state ${w}x$h (${name(f)}): gap ${c.gapDp.roundToInt()}dp ${c.spill ?: ""} ${c.cut ?: ""}"
        }
        for ((state, d) in states) stripSheet(state, d, File(dir, "$state.png"))
        assertTrue("${problems.size} strips look wrong:\n" + problems.take(60).joinToString("\n"), problems.isEmpty())
    }

    /** [check], with a flat strip's blank bands measured along its row as well as down it. */
    private fun stripCheck(root: View, f: VoucherWidget.Companion.Fit): Check {
        val c = check(root, 1)
        if (f.layout != R.layout.widget_flat) return c
        val xs = marks(root).map { it.left to it.right }.sortedBy { it.first }
        var gap = 0f; var reach = root.paddingLeft.toFloat()
        for ((l, r) in xs) { gap = maxOf(gap, l - reach); reach = maxOf(reach, r) }
        gap = maxOf(gap, root.width - root.paddingRight - reach)
        return c.copy(gapDp = maxOf(c.gapDp, gap / density))
    }

    private fun stripBad(state: String, w: Int, h: Int, c: Check) =
        (c.gapDp > MAX_GAP_DP && minOf(w, h) >= 40 && maxOf(w, h) <= 720 && state !in SPARSE && state != "not-connected" && state != "four") || c.spill != null || c.cut != null

    /** One picture per state of the strips: tall ones in a row, then flat ones stacked. */
    private fun stripSheet(state: String, d: Decision, out: File) {
        val tall = SHEET_TALL; val flat = SHEET_FLAT
        val scale = SHEET_PX_PER_DP; val label = 50f; val pad = 20f
        val tallW = tall.sumOf { (w, _) -> (w * scale + pad).toDouble() }.toFloat()
        val flatW = flat.chunked(2).maxOf { row -> row.sumOf { (w, _) -> (w * scale + pad).toDouble() } }.toFloat()
        val tallH = tall.maxOf { it.second } * scale + label + pad
        val flatH = flat.chunked(2).sumOf { row -> (row.maxOf { it.second } * scale + label + pad).toDouble() }.toFloat()
        val sheet = Bitmap.createBitmap((maxOf(tallW, flatW) + pad).roundToInt(), (tallH + flatH + pad).roundToInt(), Bitmap.Config.ARGB_8888)
        val canvas = Canvas(sheet).apply { drawColor(Color.rgb(70, 86, 110)) }
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textSize = 20f }
        val warn = Paint(text).apply { color = Color.rgb(255, 120, 120) }
        fun draw(w: Int, h: Int, x: Float, y: Float) {
            val v = render(d, w, h)
            val f = pick(d, w.toFloat(), h.toFloat())
            val bad = stripBad(state, w, h, stripCheck(v, f))
            canvas.drawText("${w}x$h", x, y + 20f, if (bad) warn else text)
            canvas.drawText(name(f), x, y + 42f, if (bad) warn else text)
            canvas.drawBitmap(Bitmap.createScaledBitmap(bitmap(v), (w * scale).roundToInt(), (h * scale).roundToInt(), true), x, y + label, null)
        }
        var x = pad
        for ((w, h) in tall) { draw(w, h, x, pad); x += w * scale + pad }
        var y = pad + tallH
        for (row in flat.chunked(2)) {
            x = pad
            for ((w, h) in row) { draw(w, h, x, y); x += w * scale + pad }
            y += row.maxOf { it.second } * scale + label + pad
        }
        out.outputStream().use { sheet.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    /** One picture per state: the widget at a grid of sizes, drawn to scale. */
    private fun sheet(state: String, d: Decision, out: File) {
        val ws = SHEET_WIDTHS; val hs = SHEET_HEIGHTS
        val scale = SHEET_PX_PER_DP; val label = 50f; val pad = 20f
        val colW = ws.map { it * scale + pad }; val rowH = hs.map { it * scale + label + pad }
        val sheet = Bitmap.createBitmap(colW.sum().roundToInt() + pad.toInt(), rowH.sum().roundToInt() + pad.toInt(), Bitmap.Config.ARGB_8888)
        val canvas = Canvas(sheet).apply { drawColor(Color.rgb(70, 86, 110)) }
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textSize = 20f }
        val warn = Paint(text).apply { color = Color.rgb(255, 120, 120) }
        var y = pad
        for ((j, h) in hs.withIndex()) {
            var x = pad
            for ((i, w) in ws.withIndex()) {
                val v = render(d, w, h)
                val f = pick(d, w.toFloat(), h.toFloat())
                val c = check(v, columns(f))
                val bad = holey(c, state, w, h, f) || c.spill != null || c.cut != null
                // The size on one line, and the layout Android picks for it on the next.
                canvas.drawText("${w}x$h", x, y + 20f, if (bad) warn else text)
                canvas.drawText(name(f), x, y + 42f, if (bad) warn else text)
                val b = bitmap(v)
                canvas.drawBitmap(Bitmap.createScaledBitmap(b, (w * scale).roundToInt(), (h * scale).roundToInt(), true), x, y + label, null)
                x += colW[i]
            }
            y += rowH[j]
        }
        out.outputStream().use { sheet.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    companion object {
        /** The tallest blank band that still reads as breathing room, not a hole. */
        const val MAX_GAP_DP = 48f
        const val MAX_GAP_SHARE = 0.08f
        /** Taller than this for its width (a tablet's column one cell wide), the groups just spread out. */
        const val MAX_RATIO = 4
        val SPARSE = setOf("sparse", "few")  // blank rows on purpose: fewer sources than rows the size reserves
        val SHEET_WIDTHS = listOf(110, 150, 180, 230, 270, 320, 370, 420, 520)
        val SHEET_HEIGHTS = listOf(110, 140, 170, 200, 230, 260, 300, 340, 400, 460, 560, 680, 800, 920, 1000)
        const val SHEET_PX_PER_DP = 1.5f
        /** Every 10 dp up to a phone's 460 tall, then every 30 dp up to a
         *  tablet's: a 12-row column on a Tab S10 Ultra is 800 to 900 dp. */
        val SIZES = (110..420 step 10).flatMap { w -> (110..460 step 10).map { w to it } } +
            (110..520 step 30).flatMap { w -> (490..1000 step 30).map { w to it } } +
            (440..520 step 20).flatMap { w -> (110..460 step 30).map { w to it } }
        val SHEET_TALL = listOf(40, 48, 60, 80, 100).flatMap { w -> listOf(200, 390, 600, 900).map { w to it } }
        val SHEET_FLAT = listOf(40, 48, 60, 80, 100).flatMap { h -> listOf(200, 400).map { it to h } }
    }
}
