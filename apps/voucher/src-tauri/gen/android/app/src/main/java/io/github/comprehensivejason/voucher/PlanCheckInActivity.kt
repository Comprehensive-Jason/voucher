package io.github.comprehensivejason.voucher

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.location.Address
import android.location.Geocoder
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.location.LocationRequest
import android.os.SystemClock
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast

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
        /** The whole attempt, reading and place lookup together. */
        private const val ATTEMPT_MS = 30_000L
    }

    private lateinit var event: Plans.Event
    private val main = Handler(Looper.getMainLooper())
    private var here: Location? = null
    /** When the reading came, by the trusted clock: it must fall while the check-in is open, however long the place lookup takes, and the plan pays from it. */
    private var readAt = 0L
    /** When this attempt began, on the clock fixes carry: a fix from before it doesn't count. */
    private var startedNanos = 0L
    private var hereDone = false
    /** What the place's name found near the reading, each with coordinates; null when the lookup failed or never answered. */
    private var places: List<Address>? = null
    private var placeDone = false
    private var answered = false
    private var started = false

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
            Plans.isCheckedIn(this, event) -> done("Already checked in.", "already")
            now >= event.end -> done("This plan has ended, so it can't check in now.", "ended")
            Plans.locationGranted(this) -> start()
            else -> requestPermissions(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION), LOCATION_REQUEST)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != LOCATION_REQUEST) return
        if (Plans.locationGranted(this)) start() else done("Checking in needs precise location.", "no-permission")
    }

    /**
     * Location is read only while the screen is up: leaving before the
     * reading comes ends the attempt. A reading already taken may still
     * finish its place lookup.
     */
    override fun onStop() {
        super.onStop()
        if (started && !hereDone && !answered) {
            answered = true
            main.removeCallbacksAndMessages(null)
            stopReading()
            Log.i("VoucherPlans", "check-in: left")
            // Nothing is left to close it, so it closes now: coming back to it after a lock would find an empty screen.
            finish()
        }
    }

    private fun start() {
        if (!Geocoder.isPresent()) return done("This phone can't look up places, so plans can't check in.", "no-geocoder")
        started = true
        startedNanos = SystemClock.elapsedRealtimeNanos()
        Toast.makeText(this, "Checking where you are…", Toast.LENGTH_SHORT).show()
        // One deadline for both halves: whatever hasn't answered by then counts as no answer.
        main.postDelayed({ hereDone = true; placeDone = true; judge() }, ATTEMPT_MS)
        read()
    }

    /**
     * Looks the place's name up near the reading, so a chain's name finds
     * the branch you're at rather than its best-known one. The search area
     * is centred on the reading rounded to about 10 km, so the map service
     * learns only the rough area, never the position itself.
     */
    private fun lookUp(loc: Location) {
        val (south, west, north, east) = Plans.near(Plans.rough(loc.latitude), Plans.rough(loc.longitude), Plans.SEARCH_KM)
        runCatching {
            Geocoder(this).getFromLocationName(event.place, Plans.SEARCH_RESULTS, south, west, north, east, object : Geocoder.GeocodeListener {
                // Only a result with coordinates can be measured; reading one without them throws.
                override fun onGeocode(addresses: MutableList<Address>) =
                    main.post { if (!placeDone) { places = addresses.filter { it.hasLatitude() && it.hasLongitude() }; placeDone = true; judge() } }.let {}
                override fun onError(errorMessage: String?) = main.post { if (!placeDone) { placeDone = true; judge() } }.let {}
            })
        }.onFailure { placeDone = true; judge() }
    }

    /**
     * One new reading from the fused provider (GPS where there is none):
     * updates run until the first fix made after the tap, and a fix the
     * provider kept from before it is passed over, never used.
     */
    private fun read() {
        val lm = getSystemService(LocationManager::class.java)
        val provider = if (lm.hasProvider(LocationManager.FUSED_PROVIDER)) LocationManager.FUSED_PROVIDER else LocationManager.GPS_PROVIDER
        if (checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) return done("Checking in needs precise location.", "no-permission")
        val request = LocationRequest.Builder(1_000L).setQuality(LocationRequest.QUALITY_HIGH_ACCURACY).build()
        runCatching { lm.requestLocationUpdates(provider, request, mainExecutor, listener) }
            .onFailure { hereDone = true; placeDone = true; judge() }
    }

    private val listener = LocationListener { loc ->
        if (hereDone || answered || loc.elapsedRealtimeNanos < startedNanos) return@LocationListener
        stopReading()
        here = loc
        readAt = TrustedClock.nowMillis(this) - loc.elapsedRealtimeAgeMillis
        hereDone = true
        lookUp(loc)
        judge()
    }

    private fun stopReading() {
        runCatching { getSystemService(LocationManager::class.java).removeUpdates(listener) }
    }

    private fun judge() {
        if (!hereDone || !placeDone || answered) return
        val loc = here
        // The nearest of what the name found: the branch you're at, if it's there.
        val at = loc?.let { l -> places?.minByOrNull { a -> FloatArray(1).also { Location.distanceBetween(l.latitude, l.longitude, a.latitude, a.longitude, it) }[0] } }
        when {
            loc == null -> done("Couldn't get your location. Try again from the notification.", "no-reading")
            loc.isMock -> done("A simulated location can't check in.", "mock")
            loc.accuracy > Plans.WORST_ACCURACY_M -> done("Your location is too rough right now (within ${loc.accuracy.toInt()} m). Try again in a minute.", "rough")
            at == null -> {
                val (text, reason) = placeMiss(event.place, places)
                done(text, reason)
            }
            readAt < event.begin - Plans.EARLY_MS -> done("Check-in opens at ${Plans.clock(event.begin - Plans.EARLY_MS)}.", "early")
            readAt >= event.end -> done("This plan has ended, so it can't check in now.", "ended")
            else -> {
                val gap = FloatArray(1)
                Location.distanceBetween(loc.latitude, loc.longitude, at.latitude, at.longitude, gap)
                if (Plans.reaches(gap[0], loc.accuracy)) {
                    Plans.checkIn(this, event, readAt)
                    Plans.dismiss(this, event)
                    val from = event.countsFrom(readAt)
                    val late = (from - event.begin) / 60_000
                    val earns = "${(event.end - from) / 60_000} min when it ends at ${Plans.clock(event.end)}"
                    done(if (late > 0) "Checked in $late min late. It earns the last $earns." else "Checked in on time. It earns all $earns.", "checked-in")
                } else {
                    done("You're ${distance(gap[0])} from ${event.place}, so this didn't check in.", "too-far")
                }
            }
        }
    }

    private fun distance(m: Float) = if (m < 1000) "${m.toInt()} m" else "%.1f km".format(m / 1000)

    /** Ends the attempt with `text` for the user; the log gets only `reason`, never the place. */
    private fun done(text: String, reason: String) {
        if (answered) return
        answered = true
        // Leaving early doesn't drop an attempt already under way: a check-in
        // made there is still true. Finishing it ends everything it started.
        main.removeCallbacksAndMessages(null)
        stopReading()
        Log.i("VoucherPlans", "check-in: $reason")
        Toast.makeText(applicationContext, text, Toast.LENGTH_LONG).show()
        finish()
    }
}

/** What to say, and the log's reason, when no place was found: [places] is null when the lookup itself failed. */
internal fun placeMiss(place: String, places: List<Address>?): Pair<String, String> =
    if (places == null) "Couldn't look up \"$place\". Try again from the notification." to "lookup-failed"
    else "Couldn't find \"$place\" near you, so this plan can't check in." to "place-not-found"
