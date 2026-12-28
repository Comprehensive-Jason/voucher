package io.github.comprehensivejason.voucher

import android.graphics.drawable.Icon
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** The Quick Settings tile: "Unlock · 9 banked". A tap Redeems one Voucher. */
class TearTileService : TileService() {
    override fun onStartListening() {
        val d = Surfaces.last
        val tile = qsTile ?: return
        tile.icon = Icon.createWithResource(this, R.drawable.ic_voucher)
        tile.label = "Voucher"
        when {
            d == null || d.status == null -> { tile.subtitle = "Not connected"; tile.state = Tile.STATE_UNAVAILABLE }
            // Still tappable: Curfew may have ended since the phone last heard.
            d.curfew -> { tile.subtitle = "Curfew"; tile.state = Tile.STATE_INACTIVE }
            d.unlockEndsAt != null -> {
                val now = TrustedClock.nowSeconds(this)
                val left = ((d.unlockEndsAt - now) / 60).coerceAtLeast(0)
                // Not once the Unlock already runs to Curfew.
                val more = d.bank > 0 && d.tearMinutes(now) > 0
                tile.subtitle = if (more) "+1 · $left min left" else "$left min left"
                tile.state = if (more) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
            }
            d.bank > 0 && d.sickSpent -> { tile.subtitle = "Sick Day · 0 left"; tile.state = Tile.STATE_INACTIVE }
            d.bank > 0 -> { tile.subtitle = "Unlock · ${d.bank} banked"; tile.state = Tile.STATE_ACTIVE }
            else -> { tile.subtitle = "No Vouchers"; tile.state = Tile.STATE_INACTIVE }
        }
        tile.updateTile()
    }

    override fun onClick() {
        // The Ledger decides: what the phone last heard may be from before Curfew ended or a Voucher was earned.
        Thread {
            // A plain no shows on the tile the tear redrew; only a missing answer is news.
            when (Enforcer.tear(this)) {
                true -> Questions.askReason(this)
                false -> {}
                null -> Surfaces.tearFailed(this)
            }
            onStartListening()
        }.start()
    }
}
