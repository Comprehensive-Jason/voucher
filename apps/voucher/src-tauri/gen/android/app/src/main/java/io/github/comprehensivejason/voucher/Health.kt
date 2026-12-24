package io.github.comprehensivejason.voucher

import android.content.Context
import android.content.Intent
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.PermissionController
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.SleepSessionRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.request.AggregateRequest
import androidx.health.connect.client.request.ReadRecordsRequest
import androidx.health.connect.client.time.TimeRangeFilter
import kotlinx.coroutines.runBlocking
import java.time.Instant

/**
 * Workout zone minutes, steps, and sleep from Health Connect. A zone minute is
 * one whose heart rate averages the Workout heart rate or more, or one inside
 * a logged workout that isn't a walk: running clears the heart rate, lifting
 * often doesn't, and walking is for Steps to pay. Each counts once. Each needs
 * only its own permissions. Sleep goes to
 * the Ledger as sessions (start, end, minutes asleep, the app that wrote
 * them) for each Day's sleep figure; it earns nothing.
 */
object Health {
    val PERMISSIONS = setOf(
        HealthPermission.getReadPermission(HeartRateRecord::class),
        HealthPermission.getReadPermission(ExerciseSessionRecord::class),
        HealthPermission.getReadPermission(StepsRecord::class),
        HealthPermission.getReadPermission(SleepSessionRecord::class),
        HealthPermission.PERMISSION_READ_HEALTH_DATA_IN_BACKGROUND,
    )
    /**
     * Asked for alongside, but not needed: without it Health Connect only
     * gives data from 30 days before access was first granted, so the first
     * sleep history reaches back that far instead of half a year.
     */
    private const val HISTORY = HealthPermission.PERMISSION_READ_HEALTH_DATA_HISTORY
    private val HEART = HealthPermission.getReadPermission(HeartRateRecord::class)
    private val EXERCISE = HealthPermission.getReadPermission(ExerciseSessionRecord::class)
    private val STEPS = HealthPermission.getReadPermission(StepsRecord::class)
    private val SLEEP = HealthPermission.getReadPermission(SleepSessionRecord::class)
    /** Stages that are time awake, taken off a session's minutes asleep. */
    private val AWAKE = setOf(
        SleepSessionRecord.STAGE_TYPE_AWAKE,
        SleepSessionRecord.STAGE_TYPE_AWAKE_IN_BED,
        SleepSessionRecord.STAGE_TYPE_OUT_OF_BED,
    )

    private fun client(ctx: Context): HealthConnectClient? =
        if (HealthConnectClient.getSdkStatus(ctx) == HealthConnectClient.SDK_AVAILABLE) HealthConnectClient.getOrCreate(ctx) else null

    fun granted(ctx: Context): Boolean = has(ctx, PERMISSIONS)

    /** Whether these permissions are granted, so one feature works without the other's. */
    private fun has(ctx: Context, wanted: Set<String>): Boolean {
        val client = client(ctx) ?: return false
        return runCatching { runBlocking { client.permissionController.getGrantedPermissions().containsAll(wanted) } }.getOrDefault(false)
    }

    /** The system screen that asks for Voucher's health permissions, or null without Health Connect. */
    fun requestIntent(ctx: Context): Intent? {
        client(ctx) ?: return null
        return PermissionController.createRequestPermissionResultContract().createIntent(ctx, PERMISSIONS + HISTORY)
    }

    data class Workout(val zoneMinutes: Int, val title: String?)

    /** Whether a logged session of this kind counts in full: a walk earns only by heart rate, as it's Steps'. */
    internal fun isWorkout(exerciseType: Int): Boolean = exerciseType != ExerciseSessionRecord.EXERCISE_TYPE_WALKING

    /**
     * How many minutes count: each one (by epoch minute) whose heart rate
     * averages `workoutHeartRate` or more, and each one a session in
     * `sessions` covers, once however many say so.
     */
    internal fun zoneMinutes(perMinute: Map<Long, Double>, workoutHeartRate: Int, sessions: List<LongRange>): Int {
        val counted = perMinute.filterValues { it >= workoutHeartRate }.keys.toMutableSet()
        sessions.forEach { counted.addAll(it) }
        return counted.size
    }

    /** The epoch minutes a session from `start` to `end` touches between `from` and `until`. */
    internal fun minutesOf(start: Instant, end: Instant, from: Instant, until: Instant): LongRange {
        val a = maxOf(start, from)
        val b = minOf(end, until)
        return if (!a.isBefore(b)) LongRange.EMPTY else (a.epochSecond / 60)..(b.minusNanos(1).epochSecond / 60)
    }

    /**
     * Zone minutes from `from` to `until`, and the name of the latest workout, or null
     * without access to either heart rate or workouts. Each counts without the other.
     */
    fun since(ctx: Context, from: Instant, workoutHeartRate: Int, until: Instant): Workout? {
        val client = client(ctx) ?: return null
        val heart = has(ctx, setOf(HEART))
        val exercise = has(ctx, setOf(EXERCISE))
        // A Day the Ledger's clock has begun before the phone's has nothing yet.
        if ((!heart && !exercise) || !from.isBefore(until)) return null
        val range = TimeRangeFilter.between(from, until)
        val perMinute = if (!heart) emptyMap() else runCatching {
            runBlocking {
                // A long workout Day is more records than one page holds.
                val beats = mutableListOf<HeartRateRecord.Sample>()
                var page: String? = null
                do {
                    val reply = client.readRecords(ReadRecordsRequest(HeartRateRecord::class, range, pageToken = page))
                    // A record that runs past either end brings all its samples; only those inside count,
                    // so a workout across Curfew's end isn't counted on both Days.
                    reply.records.forEach { r -> r.samples.filterTo(beats) { !it.time.isBefore(from) && it.time.isBefore(until) } }
                    page = reply.pageToken
                } while (page != null)
                beats.groupBy { it.time.epochSecond / 60 }.mapValues { (_, s) -> s.map { it.beatsPerMinute }.average() }
            }
        }.getOrNull() ?: return null
        val sessions = if (!exercise) emptyList() else runCatching {
            runBlocking {
                val out = mutableListOf<ExerciseSessionRecord>()
                var page: String? = null
                do {
                    val reply = client.readRecords(ReadRecordsRequest(ExerciseSessionRecord::class, range, pageToken = page))
                    reply.records.filterTo(out) { isWorkout(it.exerciseType) }
                    page = reply.pageToken
                } while (page != null)
                out
            }
        }.getOrNull() ?: return null
        val zone = zoneMinutes(perMinute, workoutHeartRate, sessions.map { minutesOf(it.startTime, it.endTime, from, until) })
        return Workout(zone, sessions.maxByOrNull { it.startTime }?.title)
    }

    /** Steps from `from` to `until`, from every app writing to Health Connect, or null without access. */
    fun stepsSince(ctx: Context, from: Instant, until: Instant): Long? {
        val client = client(ctx) ?: return null
        if (!has(ctx, setOf(STEPS))) return null
        return runCatching {
            runBlocking {
                client.aggregate(AggregateRequest(setOf(StepsRecord.COUNT_TOTAL), TimeRangeFilter.between(from, until)))[StepsRecord.COUNT_TOTAL]
            }
        }.getOrNull()
    }

    /** One sleep session: minutes asleep are the session less its awake stages (all of it without stages). */
    data class Night(val start: Instant, val end: Instant, val asleep: Int, val stages: Boolean, val origin: String?)

    /** Sleep sessions from every app writing to Health Connect since `from`, or null without access. */
    fun sleepSince(ctx: Context, from: Instant): List<Night>? {
        val client = client(ctx) ?: return null
        if (!has(ctx, setOf(SLEEP))) return null
        val pm = ctx.packageManager
        val label = { pkg: String -> runCatching { pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString() }.getOrDefault(pkg) }
        return runCatching {
            runBlocking {
                val out = mutableListOf<Night>()
                var page: String? = null
                do {
                    val reply = client.readRecords(
                        ReadRecordsRequest(SleepSessionRecord::class, TimeRangeFilter.between(from, Instant.now()), pageToken = page),
                    )
                    for (r in reply.records) {
                        val awake = r.stages.filter { it.stage in AWAKE }.sumOf { it.endTime.toEpochMilli() - it.startTime.toEpochMilli() }
                        val asleep = ((r.endTime.toEpochMilli() - r.startTime.toEpochMilli() - awake) / 60_000).toInt().coerceAtLeast(0)
                        out.add(Night(r.startTime, r.endTime, asleep, r.stages.isNotEmpty(), label(r.metadata.dataOrigin.packageName)))
                    }
                    page = reply.pageToken
                } while (page != null)
                out
            }
        }.getOrNull()
    }
}
