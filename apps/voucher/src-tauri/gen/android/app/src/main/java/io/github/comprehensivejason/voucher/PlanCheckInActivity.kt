package io.github.comprehensivejason.voucher

import android.Manifest
import android.app.Activity
import android.app.NotificationManager
import android.content.pm.PackageManager
import android.location.Address
import android.location.Geocoder
import android.location.Location
import android.location.LocationManager
import android.os.Bundle
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * One check-in for one Plans event (ADR 0024), opened from its notification.
 * It shows nothing of its own: it takes a single location reading while it
 * is in front, looks up the event's place with Android's geocoder, and
 * checks in if the two are within reach. The answer is a toast; on a miss
 * the notification stays, so it can be tried again while the plan runs.
 */
class PlanCheckInActivity : Activity() {
    companion object {
        const val ID = "plan_id"
        const val BEGIN = "plan_begin"
        const val END = "plan_end"
        const val PLACE = "plan_place"
        private const val LOCATION_REQUEST = 51
        private const val READING_MS = 30_000L
    }

    private lateinit var event: Plans.Event
    private val main = Handler(Looper.getMainLooper())
    private var here: Location? = null
    private var hereDone = false
    private var place: Address? = null
    private var placeDone = false
    private var answered = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        event = Plans.Event(
            intent.getLongExtra(ID, -1),
            intent.getLongExtra(BEGIN, 0),
            intent.getLongExtra(END, 0),
            intent.getStringExtra(PLACE).orEmpty(),
        )
        val now = TrustedClock.nowMillis(this)
        when {
            event.id < 0 || event.place.isEmpty() -> finish()
            Plans.isCheckedIn(this, event.key) -> done("Already checked in.")
            now >= event.end -> done("This plan has ended, so it can't check in now.")
            Plans.locationGranted(this) -> start()
            else -> requestPermissions(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION), LOCATION_REQUEST)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != LOCATION_REQUEST) return
        if (Plans.locationGranted(this)) start() else done("Checking in needs precise location.")
    }

    private fun start() {
        if (!Geocoder.isPresent()) return done("This phone can't look up places, so plans can't check in.")
        Toast.makeText(this, "Checking where you are…", Toast.LENGTH_SHORT).show()
        read()
        Geocoder(this).getFromLocationName(event.place, 1, object : Geocoder.GeocodeListener {
            override fun onGeocode(addresses: MutableList<Address>) = main.post { place = addresses.firstOrNull(); placeDone = true; judge() }.let {}
            override fun onError(errorMessage: String?) = main.post { placeDone = true; judge() }.let {}
        })
    }

    /** One reading from the fused provider (GPS where there is none), given up after [READING_MS]. */
    private fun read() {
        val lm = getSystemService(LocationManager::class.java)
        val provider = if (lm.hasProvider(LocationManager.FUSED_PROVIDER)) LocationManager.FUSED_PROVIDER else LocationManager.GPS_PROVIDER
        val cancel = CancellationSignal()
        main.postDelayed({ if (!hereDone) { cancel.cancel(); hereDone = true; judge() } }, READING_MS)
        if (checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) return done("Checking in needs precise location.")
        runCatching {
            lm.getCurrentLocation(provider, cancel, mainExecutor) { loc -> if (!hereDone) { here = loc; hereDone = true; judge() } }
        }.onFailure { hereDone = true; judge() }
    }

    private fun judge() {
        if (!hereDone || !placeDone || answered) return
        val loc = here
        val at = place
        val now = TrustedClock.nowMillis(this)
        when {
            loc == null -> done("Couldn't get your location. Try again from the notification.")
            loc.isMock -> done("A simulated location can't check in.")
            loc.accuracy > Plans.WORST_ACCURACY_M -> done("Your location is too rough right now (within ${loc.accuracy.toInt()} m). Try again in a minute.")
            at == null -> done("Couldn't find \"${event.place}\" on the map, so this plan can't check in.")
            now >= event.end -> done("This plan has ended, so it can't check in now.")
            else -> {
                val gap = FloatArray(1)
                Location.distanceBetween(loc.latitude, loc.longitude, at.latitude, at.longitude, gap)
                if (Plans.reaches(gap[0], loc.accuracy)) {
                    Plans.checkIn(this, event.key)
                    getSystemService(NotificationManager::class.java).cancel(Plans.notificationId(event))
                    val ends = Instant.ofEpochMilli(event.end).atZone(ZoneId.systemDefault()).format(DateTimeFormatter.ofPattern("HH:mm"))
                    done("Checked in. It earns its ${(event.end - event.begin) / 60_000} min when it ends at $ends.")
                } else {
                    done("You're ${distance(gap[0])} from ${event.place}, so this didn't check in.")
                }
            }
        }
    }

    private fun distance(m: Float) = if (m < 1000) "${m.toInt()} m" else "%.1f km".format(m / 1000)

    private fun done(text: String) {
        if (answered) return
        answered = true
        Log.i("VoucherPlans", text)
        Toast.makeText(applicationContext, text, Toast.LENGTH_LONG).show()
        finish()
    }
}
