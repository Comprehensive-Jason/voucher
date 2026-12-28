package io.github.comprehensivejason.voucher.wear

import androidx.concurrent.futures.CallbackToFutureAdapter
import androidx.wear.protolayout.ColorBuilders.argb
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.DimensionBuilders.degrees
import androidx.wear.protolayout.DimensionBuilders.dp
import androidx.wear.protolayout.DimensionBuilders.expand
import androidx.wear.protolayout.DimensionBuilders.sp
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.LayoutElementBuilders.Arc
import androidx.wear.protolayout.LayoutElementBuilders.ArcLine
import androidx.wear.protolayout.LayoutElementBuilders.Box
import androidx.wear.protolayout.LayoutElementBuilders.FontStyle
import androidx.wear.protolayout.LayoutElementBuilders.Image
import androidx.wear.protolayout.LayoutElementBuilders.LayoutElement
import androidx.wear.protolayout.LayoutElementBuilders.Text
import androidx.wear.protolayout.ActionBuilders
import androidx.wear.protolayout.ModifiersBuilders.Clickable
import androidx.wear.protolayout.ModifiersBuilders.Modifiers
import androidx.wear.protolayout.ModifiersBuilders.Padding
import androidx.wear.protolayout.ModifiersBuilders.Semantics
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
 * The Bank Tile: one picture (TileArt), drawn from the phone's last Glance. The
 * preview on Rules (Extras, Wallpaper and watch) draws the same.
 */
class BankTileService : TileService() {
    override fun onTileRequest(request: RequestBuilders.TileRequest): ListenableFuture<TileBuilders.Tile> {
        val glance = Glances.last(this)
        if (glance == null) Glances.fetch(this)
        val size = request.deviceConfiguration.screenWidthDp.toFloat()
        val now = System.currentTimeMillis() / 1000
        // The Tile holds every picture: the daytime one as its default, one for
        // just before Curfew, and the Curfew one for the window the Glance names,
        // so it changes on time, and its ring fills, even with the phone away.
        val timeline = Timeline.Builder()
        for ((at, valid) in entries(glance, now)) timeline.addTimelineEntry(entry(layout(glance, size, at),
            valid?.let { TimeInterval.Builder().setStartMillis(it.first * 1000).setEndMillis((it.last + 1) * 1000).build() }))
        val window = glance?.let { curfewWindow(it, now) }
        val tile = TileBuilders.Tile.Builder()
            .setResourcesVersion(version(glance, pixels(request.deviceConfiguration)))
            .setTileTimeline(timeline.build())
        // And asked for again at the next edge, for the window after that.
        window?.let { tile.setFreshnessIntervalMillis(((if (now < it.first) it.first else it.last + 1) - now) * 1000) }
        return done(tile.build())
    }

    /** `valid` null: the default, drawn whenever no other entry is valid. */
    private fun entry(root: LayoutElement, valid: TimeInterval?) = TimelineEntry.Builder()
        .setLayout(LayoutElementBuilders.Layout.Builder().setRoot(root).build())
        .apply { valid?.let { setValidity(it) } }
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
            .addContent(if (glance == null) waiting(size) else picture(glance, time(glance, at)))
            .apply { if (glance != null && !glance.released && glance.curfewDone(at) > 0f) addContent(passed(glance.curfewDone(at), size)) }
            .build()
    }

    override fun onTileResourcesRequest(request: RequestBuilders.ResourcesRequest): ListenableFuture<ResourceBuilders.Resources> {
        val resources = ResourceBuilders.Resources.Builder().setVersion(request.version)
        Glances.last(this)?.let { glance ->
            val art = TileArt(this)
            val px = pixels(request.deviceConfiguration)
            for (time in TileArt.Time.entries) resources.addIdToImageMapping(id(time),
                ResourceBuilders.ImageResource.Builder().setInlineResource(
                    ResourceBuilders.InlineImageResource.Builder()
                        .setData(art.png(glance, time, px)).setWidthPx(px).setHeightPx(px)
                        // Undefined means the bytes are a whole image file, here a PNG.
                        .setFormat(ResourceBuilders.IMAGE_FORMAT_UNDEFINED)
                        .build()
                ).build())
        }
        return done(resources.build())
    }

    internal companion object {
        /** Goes up when TileArt draws differently, so watches don't keep the old picture. */
        private const val DRAWING = 4

        /** How often the ring moves in Curfew, in seconds. */
        private const val STEP = 15 * 60L

        /** Names the pictures: the watch asks for them again only when this changes. */
        fun version(g: Glance?, px: Int) = "$DRAWING-$px-${g?.toJson()?.toString()?.hashCode() ?: 0}"

        private fun id(time: TileArt.Time) = time.name.lowercase()

        private fun pixels(d: DeviceParameters) = Math.round(d.screenWidthDp * d.screenDensity)

        /** The running or next Curfew, in seconds since 1970 (its last
         *  second included), when the Glance names one that hasn't ended. */
        fun curfewWindow(g: Glance, now: Long): LongRange? {
            val start = g.curfewStartsAt ?: return null
            val end = g.curfewEndsAt ?: return null
            return if (end > now && end > start) start until end else null
        }

        /** Which picture shows at [at] (seconds since 1970). */
        fun time(g: Glance, at: Long): TileArt.Time = when {
            g.curfewAt(at) -> TileArt.Time.NIGHT
            g.sickSpent(at) -> TileArt.Time.SICK
            g.tearMinutes(at) < g.unlockMinutes -> TileArt.Time.LATE
            else -> TileArt.Time.DAY
        }

        /** The Tile's entries: the moment each is drawn as of, and the
         *  seconds it's valid for (null: the default, drawn whenever no
         *  other entry is valid). The time before Curfew that's shorter than
         *  a Voucher is one entry, or all of it if the running Unlock ends in
         *  that time; on a sick Day that has torn its most, so is all of the
         *  time until Curfew. Curfew is cut into STEPs, each drawn as of
         *  its first second, leaving out the ones already over. */
        fun entries(g: Glance?, now: Long): List<Pair<Long, LongRange?>> {
            val window = g?.let { curfewWindow(it, now) } ?: return listOf(now to null)
            val steps = (window step STEP).map { it..minOf(it + STEP - 1, window.last) }.filter { it.last >= now }
            val full = window.first - g.unlockMinutes * 60L
            val late = maxOf(now, if ((g.unlockEndsAt ?: 0) > full || g.sickSpent(now)) now else full + 1) until window.first
            return listOf<Pair<Long, LongRange?>>(window.last + 1 to null) + listOfNotNull(late.takeIf { !it.isEmpty() }?.let { it.first to it }) + steps.map { it.first to it }
        }

        fun <T> done(value: T): ListenableFuture<T> = CallbackToFutureAdapter.getFuture { it.set(value); "tile" }

        fun text(words: String, size: Float, color: Int) = Text.Builder()
            .setText(words)
            .setMaxLines(3)
            .setFontStyle(
                FontStyle.Builder()
                    .setSize(sp(size))
                    .setColor(argb(color))
                    .setWeight(LayoutElementBuilders.FONT_WEIGHT_NORMAL)
                    .build()
            )
            .build()

        fun picture(g: Glance, time: TileArt.Time): LayoutElement = Image.Builder()
            .setResourceId(id(time))
            .setWidth(expand()).setHeight(expand())
            .setModifiers(Modifiers.Builder().setSemantics(
                Semantics.Builder().setContentDescription(TileArt.says(g, time)).build()
            ).build())
            .build()

        /** How much of Curfew has passed, over the picture's empty ring (TileArt): from the top, clockwise. */
        fun passed(share: Float, size: Float): LayoutElement = Box.Builder()
            .setWidth(expand()).setHeight(expand())
            .setModifiers(Modifiers.Builder().setPadding(Padding.Builder()
                .setAll(dp((Grid.DRAWN / 2 - TileArt.EDGE - TileArt.EDGE_BAND / 2) / Grid.DRAWN * size)).build()).build())
            .addContent(Arc.Builder()
                .setAnchorAngle(degrees(0f)).setAnchorType(LayoutElementBuilders.ARC_ANCHOR_START)
                .addContent(ArcLine.Builder()
                    .setLength(degrees(360 * share))
                    .setThickness(dp(TileArt.EDGE_BAND / Grid.DRAWN * size))
                    .setColor(argb(VoucherColors.NIGHT))
                    .build())
                .build())
            .build()

        /** Before the phone has sent anything. */
        fun waiting(size: Float): LayoutElement = Box.Builder()
            .setWidth(expand()).setHeight(expand())
            .setModifiers(Modifiers.Builder().setPadding(Padding.Builder().setAll(dp(size * 0.18f)).build()).build())
            .addContent(text("Open Voucher on your phone", 15f, VoucherColors.MUTED))
            .build()
    }
}
