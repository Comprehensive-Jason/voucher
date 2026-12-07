package io.github.comprehensivejason.voucher.wear

import androidx.concurrent.futures.CallbackToFutureAdapter
import androidx.wear.protolayout.ColorBuilders.argb
import androidx.wear.protolayout.DimensionBuilders.degrees
import androidx.wear.protolayout.DimensionBuilders.dp
import androidx.wear.protolayout.DimensionBuilders.expand
import androidx.wear.protolayout.DimensionBuilders.sp
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.LayoutElementBuilders.Arc
import androidx.wear.protolayout.LayoutElementBuilders.ArcLine
import androidx.wear.protolayout.LayoutElementBuilders.Box
import androidx.wear.protolayout.LayoutElementBuilders.Column
import androidx.wear.protolayout.LayoutElementBuilders.FontStyle
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.LayoutElementBuilders.Text
import androidx.wear.protolayout.ActionBuilders
import androidx.wear.protolayout.ModifiersBuilders.Clickable
import androidx.wear.protolayout.ModifiersBuilders.Modifiers
import androidx.wear.protolayout.ModifiersBuilders.Padding
import androidx.wear.protolayout.ResourceBuilders
import androidx.wear.protolayout.TimelineBuilders.TimeInterval
import androidx.wear.protolayout.TimelineBuilders.Timeline
import androidx.wear.protolayout.TimelineBuilders.TimelineEntry
import androidx.wear.tiles.RequestBuilders
import androidx.wear.tiles.TileBuilders
import androidx.wear.tiles.TileService
import com.google.common.util.concurrent.ListenableFuture
import io.github.comprehensivejason.voucher.VoucherColors
import io.github.comprehensivejason.voucher.watch.Glance

/**
 * The Bank Tile, as the preview on Rules (Extras, Wallpaper and watch) draws
 * it: the Bank as the outer ring, and inside it the three sources closest to
 * their next Voucher. Drawn from the phone's last Glance.
 */
class BankTileService : TileService() {
    override fun onTileRequest(request: RequestBuilders.TileRequest): ListenableFuture<TileBuilders.Tile> {
        val glance = Glances.last(this)
        if (glance == null) Glances.fetch(this)
        val size = request.deviceConfiguration.screenWidthDp.toFloat()
        val now = System.currentTimeMillis() / 1000
        // When Curfew next starts or ends: the Tile holds a second layout
        // from then, so its ring changes on time even with the phone away.
        val change = listOfNotNull(glance?.curfewStartsAt, glance?.curfewEndsAt).filter { it > now }.minOrNull()
        val timeline = if (glance == null || change == null) Timeline.fromLayoutElement(layout(glance, size, now))
        else Timeline.Builder()
            .addTimelineEntry(entry(layout(glance, size, now), TimeInterval.Builder().setEndMillis(change * 1000).build()))
            .addTimelineEntry(entry(layout(glance, size, change), TimeInterval.Builder().setStartMillis(change * 1000).build()))
            .build()
        val tile = TileBuilders.Tile.Builder()
            .setResourcesVersion(RESOURCES)
            .setTileTimeline(timeline)
        // And asked for again then, for the change after that.
        change?.let { tile.setFreshnessIntervalMillis((it - now) * 1000) }
        return done(tile.build())
    }

    private fun entry(root: LayoutElement, valid: TimeInterval) = TimelineEntry.Builder()
        .setLayout(LayoutElementBuilders.Layout.Builder().setRoot(root).build())
        .setValidity(valid)
        .build()

    /** The Tile as it is at `at` (seconds since 1970). */
    private fun layout(glance: Glance?, size: Float, at: Long): LayoutElement {
        // A tap anywhere on the Tile opens the app.
        return Box.Builder().setWidth(expand()).setHeight(expand())
            .setModifiers(Modifiers.Builder().setClickable(
                Clickable.Builder().setId("open").setOnClick(
                    ActionBuilders.LaunchAction.Builder().setAndroidActivity(
                        ActionBuilders.AndroidActivity.Builder()
                            .setPackageName(packageName)
                            .setClassName(MainActivity::class.java.name)
                            .build()
                    ).build()
                ).build()
            ).build())
            .addContent(if (glance == null) waiting(size) else rings(glance, size, at))
            .build()
    }

    override fun onTileResourcesRequest(request: RequestBuilders.ResourcesRequest): ListenableFuture<ResourceBuilders.Resources> =
        done(ResourceBuilders.Resources.Builder().setVersion(RESOURCES).build())

    private companion object {
        const val RESOURCES = "1"

        /** The preview's drawing is 200 across; this scales it to the watch. */
        const val DRAWN = 200f

        fun <T> done(value: T): ListenableFuture<T> = CallbackToFutureAdapter.getFuture { it.set(value); "tile" }

        /** A share of a color, for a ring's track. */
        fun faded(color: Int, alpha: Float) = (Math.round(alpha * 255) shl 24) or (color and 0xFFFFFF)

        /** One ring of the drawing: radius [r] and stroke [width] in the preview's units. */
        fun ring(scale: Float, r: Float, width: Float, track: Int, fill: Int, share: Double): LayoutElement {
            val arc = Arc.Builder()
                .setAnchorAngle(degrees(0f))
                .setAnchorType(LayoutElementBuilders.ARC_ANCHOR_START)
                .addContent(line(360f, width * scale, track))
            if (share > 0) arc.addContent(line((360 * share).toFloat(), width * scale, fill))
            val inset = (DRAWN / 2 - r - width / 2) * scale
            return Box.Builder()
                .setWidth(expand()).setHeight(expand())
                .setModifiers(Modifiers.Builder().setPadding(Padding.Builder().setAll(dp(inset)).build()).build())
                .addContent(arc.build())
                .build()
        }

        fun line(degreesLong: Float, thickness: Float, color: Int) = ArcLine.Builder()
            .setLength(degrees(degreesLong))
            .setThickness(dp(thickness))
            .setColor(argb(color))
            .setStrokeCap(LayoutElementBuilders.STROKE_CAP_ROUND)
            .build()

        fun text(words: String, size: Float, color: Int, bold: Boolean) = Text.Builder()
            .setText(words)
            .setMaxLines(3)
            .setFontStyle(
                FontStyle.Builder()
                    .setSize(sp(size))
                    .setColor(argb(color))
                    .setWeight(if (bold) LayoutElementBuilders.FONT_WEIGHT_BOLD else LayoutElementBuilders.FONT_WEIGHT_NORMAL)
                    .build()
            )
            .build()

        fun rings(g: Glance, size: Float, at: Long): LayoutElement {
            val scale = size / DRAWN
            val box = Box.Builder().setWidth(expand()).setHeight(expand())
            // The Bank, the outer ring.
            box.addContent(ring(scale, 88f, 12f, VoucherColors.VOUCHER_WASH,
                if (g.curfewAt(at)) VoucherColors.NIGHT else VoucherColors.VOUCHER, g.bank.toDouble() / g.limit))
            // The three sources closest to their next Voucher, inside it.
            g.rings.forEachIndexed { i, s ->
                box.addContent(ring(scale, 68f - i * 15, 9f, faded(s.color, 0.22f), s.color, s.share))
            }
            box.addContent(
                Column.Builder()
                    .setHorizontalAlignment(LayoutElementBuilders.HORIZONTAL_ALIGN_CENTER)
                    .addContent(text("${g.bank}", 34 * scale, VoucherColors.INK, bold = true))
                    .addContent(text("of ${g.limit}", 12 * scale, VoucherColors.MUTED, bold = false))
                    .build()
            )
            return box.build()
        }

        /** Before the phone has sent anything. */
        fun waiting(size: Float): LayoutElement = Box.Builder()
            .setWidth(expand()).setHeight(expand())
            .setModifiers(Modifiers.Builder().setPadding(Padding.Builder().setAll(dp(size * 0.18f)).build()).build())
            .addContent(text("Open Voucher on your phone", 15f, VoucherColors.MUTED, bold = false))
            .build()
    }
}
