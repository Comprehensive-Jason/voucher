package io.github.comprehensivejason.voucher.watch

import io.github.comprehensivejason.voucher.VoucherColors
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneId
import java.time.ZonedDateTime

class GlanceTest {
    private fun source(id: String, every: Int, progress: Int, on: Boolean = true, color: String? = null) =
        JSONObject().put("id", id).put("name", id.replaceFirstChar { it.uppercase() })
            .put("on", on).put("every", every).put("progress", progress)
            .apply { if (color != null) put("color", color) }

    private fun status(vararg sources: JSONObject, bank: Int = 9, limit: Int? = 24) = JSONObject()
        .put("bank", bank)
        .put("settings", JSONObject().apply { if (limit != null) put("bank_limit", limit) })
        .put("today", JSONObject().put("sources", JSONArray(sources.toList())))

    @Test
    fun todayCarriesEverySwitchedOnSourceClosestFirstWithTheGoalAndStreak() {
        val s = status(
            source("tasks", 30, 10).put("kind", "tasks").put("earned", 2),
            source("anki", 30, 12).put("kind", "focus"),
            source("reading", 30, 24).put("kind", "focus").put("earned", 2),
            source("steps", 2000, 1900, on = false).put("kind", "steps"),
        )
        s.getJSONObject("settings").put("unlock_minutes", 20).put("curfew_end", "06:30")
        s.getJSONObject("today").put("earned", 5).put("goal", 16).put("streak", 3)
        val g = Glance.of(s, null, curfew = false, released = false)
        assertEquals(listOf("Reading", "Anki", "Tasks"), g.sources.map { it.name })
        assertEquals(2, g.sources[0].earned)
        assertEquals("6 min", g.sources[0].left)
        assertEquals("20 task min", g.sources[2].left)
        assertEquals(5, g.goalDone)
        assertEquals(16, g.goalTarget)
        assertEquals(3, g.streak)
        assertEquals(20, g.unlockMinutes)
        assertEquals("06:30", g.curfewEnd)
    }

    @Test
    fun whatIsLeftIsInTheSourcesOwnUnit() {
        val g = Glance.of(status(
            source("workout", 15, 9).put("kind", "workout"),
            source("steps", 2000, 800).put("kind", "steps"),
        ), null, curfew = false, released = false)
        assertEquals(listOf("6 zone min", "1,200 steps"), g.sources.map { it.left })
    }

    @Test
    fun ringsAreTheThreeSourcesClosestToTheirNextVoucher() {
        val g = Glance.of(status(
            source("anki", 30, 3),
            source("reading", 30, 27),
            source("workout", 15, 9),
            source("steps", 2000, 1800),
            source("obsidian", 30, 12),
        ), null, curfew = false, released = false)
        assertEquals(listOf("Reading", "Steps", "Workout"), g.rings.map { it.name })
        assertEquals(0.9, g.rings[0].share, 1e-9)
    }

    @Test
    fun switchedOffSourcesAndTasksHaveNoRing() {
        val g = Glance.of(status(
            source("steps", 2000, 1900, on = false),
            source("tasks", 1, 0),
            source("anki", 30, 6),
        ), null, curfew = false, released = false)
        assertEquals(listOf("Anki"), g.rings.map { it.name })
    }

    @Test
    fun aRingStopsFullAndColorsComeFromRulesOrTheDefaults() {
        val g = Glance.of(status(
            source("workout", 15, 40),
            source("anki", 30, 0, color = "#123456"),
        ), null, curfew = false, released = false)
        assertEquals(1.0, g.rings[0].share, 1e-9)
        assertEquals(VoucherColors.SOURCE_DEFAULTS["workout"], g.rings[0].color)
        assertEquals(0xFF123456.toInt(), g.rings[1].color)
    }

    @Test
    fun uncoloredSourcesTakeTheAppsDefaults() {
        val g = Glance.of(status(source("readwise", 30, 6)), null, curfew = false, released = false)
        // An id from before groups keeps its shipped color (Light olive), not grey.
        assertEquals(0xFFC1D58A.toInt(), g.rings[0].color)
        assertEquals(0xFF8BA60C.toInt(), VoucherColors.defaultOf("moonreader"))
        // A group the person made takes a spare by its id's hash, as sources.ts
        // does: "learning" sums to 848, 848 % 7 = 1, Light olive; "chinese" to
        // 735, 735 % 7 = 0, Light cyan.
        assertEquals(0xFFC1D58A.toInt(), VoucherColors.defaultOf("learning"))
        assertEquals(0xFF7DD9FB.toInt(), VoucherColors.defaultOf("chinese"))
    }

    @Test
    fun aBankWithoutALimitUsesTheAppsFallback() {
        assertEquals(24, Glance.of(status(limit = null), null, curfew = false, released = false).limit)
        assertEquals(12, Glance.of(status(limit = 12), null, curfew = false, released = false).limit)
    }

    @Test
    fun theWatchReadsBackWhatThePhoneSent() {
        val sent = Glance.of(status(source("reading", 30, 15), bank = 3), 1_800_000_000L, curfew = true, released = false)
        assertEquals(sent, Glance.fromJson(JSONObject(sent.toJson().toString())))
        val none = sent.copy(unlockEndsAt = null)
        assertNull(Glance.fromJson(JSONObject(none.toJson().toString())).unlockEndsAt)
        val timed = Glance.of(status(source("reading", 30, 15)), null, curfew = false, released = false, now = 1_800_000_000L)
        assertEquals(timed, Glance.fromJson(JSONObject(timed.toJson().toString())))
    }

    private val la = ZoneId.of("America/Los_Angeles")
    private fun at(day: Int, hour: Int, minute: Int = 0) =
        ZonedDateTime.of(2026, 12, day, hour, minute, 0, 0, la).toEpochSecond()
    private fun rules(start: String, end: String) =
        JSONObject().put("curfew_start", start).put("curfew_end", end).put("time_zone", la.id)

    @Test
    fun curfewIsTheRunningOneOrTheNext() {
        val night = rules("22:00", "06:00")
        // Afternoon: tonight's.
        assertEquals(at(6, 22) to at(7, 6), Glance.curfewAround(night, at(6, 15)))
        // Before midnight and after it: the one that began last night.
        assertEquals(at(6, 22) to at(7, 6), Glance.curfewAround(night, at(6, 23)))
        assertEquals(at(5, 22) to at(6, 6), Glance.curfewAround(night, at(6, 3)))
        // The moment it ends, the next one.
        assertEquals(at(6, 22) to at(7, 6), Glance.curfewAround(night, at(6, 6)))
        // A Curfew that starts after midnight.
        val late = rules("01:00", "07:00")
        assertEquals(at(7, 1) to at(7, 7), Glance.curfewAround(late, at(6, 12)))
        assertEquals(at(6, 1) to at(6, 7), Glance.curfewAround(late, at(6, 2)))
        // The same start and end: no Curfew.
        assertNull(Glance.curfewAround(rules("06:00", "06:00"), at(6, 12)))
    }

    @Test
    fun theWatchKeepsCurfewsTimeWithThePhoneAsleep() {
        val s = status(source("reading", 30, 15))
        s.getJSONObject("settings").put("curfew_start", "22:00").put("curfew_end", "06:00").put("time_zone", la.id)
        // Sent in the afternoon, so the flag says no Curfew.
        val g = Glance.fromJson(JSONObject(Glance.of(s, null, curfew = false, released = false, now = at(6, 15)).toJson().toString()))
        assertFalse(g.curfewAt(at(6, 21, 59)))
        assertTrue(g.curfewAt(at(6, 22)))
        assertTrue(g.curfewAt(at(7, 5, 59)))
        assertFalse(g.curfewAt(at(7, 6)))
        // The ring: empty at the start, three quarters with six of eight hours gone, none outside.
        assertEquals(0f, g.curfewDone(at(6, 21, 59)), 0f)
        assertEquals(0f, g.curfewDone(at(6, 22)), 0f)
        assertEquals(0.75f, g.curfewDone(at(7, 4)), 0f)
        assertEquals(0f, g.curfewDone(at(7, 6)), 0f)
    }

    @Test
    fun theKeptReasonReachesTheWatchWhileItsUnlockRuns() {
        fun sent(s: JSONObject, endsAt: Long?) =
            Glance.fromJson(JSONObject(Glance.of(s, endsAt, curfew = false, released = false).toJson().toString())).keptReason
        val s = status().put("unlock", JSONObject().put("kept_reason", "bored"))
        assertEquals("bored", sent(s, 100))
        assertNull(sent(s, null))
        assertNull(sent(status().put("unlock", JSONObject()), 100))
    }

    @Test
    fun theKeptReasonIsAlwaysOnTheWatchsFirstScreen() {
        for (kept in Glance.REASONS) {
            val rows = Glance.reasonRows(kept.lowercase())
            assertTrue(kept, rows.take(3).any { kept in it })
            assertEquals(Glance.REASONS.toSet(), rows.flatten().toSet())
        }
        assertEquals(Glance.REASONS, Glance.reasonRows(null).flatten())
    }

    @Test
    fun aGlanceFromAnOlderPhoneFallsBackToTheFlag() {
        val old = JSONObject(Glance.of(status(), null, curfew = true, released = false).toJson().toString())
        assertFalse(old.has("curfewStartsAt"))
        val g = Glance.fromJson(old)
        assertNull(g.curfewStartsAt)
        assertTrue(g.curfewAt(at(6, 15)))
        assertEquals(0f, g.curfewDone(at(6, 15)), 0f)
    }

    @Test
    fun anOlderWatchStillReadsTheFlag() {
        val s = status()
        s.getJSONObject("settings").put("curfew_start", "22:00").put("curfew_end", "06:00").put("time_zone", la.id)
        val sent = JSONObject(Glance.of(s, null, curfew = true, released = false, now = at(6, 23)).toJson().toString())
        assertTrue(sent.getBoolean("curfew"))
        assertEquals("06:00", sent.getString("curfewEnd"))
    }

    @Test
    fun aTearAddsOnlyWhatFitsBeforeCurfew() {
        val curfew = 1_800_000_000L
        fun adds(now: Long, unlockEndsAt: Long? = null) = Glance.tearMinutes(20, unlockEndsAt, curfew, now)
        assertEquals(20, adds(curfew - 3600))
        assertEquals(20, adds(curfew - 20 * 60))
        assertEquals(8, adds(curfew - 8 * 60))
        assertEquals(0, adds(curfew - 59))
        // Stacked onto a running Unlock, it counts from that one's end.
        assertEquals(5, adds(curfew - 3600, unlockEndsAt = curfew - 5 * 60))
        assertEquals(0, adds(curfew - 3600, unlockEndsAt = curfew))
        // One that ended already doesn't count.
        assertEquals(20, adds(curfew - 3600, unlockEndsAt = curfew - 7200))
        // No Curfew, or a phone too old to send it.
        assertEquals(20, Glance.tearMinutes(20, null, null, curfew))
    }

    @Test
    fun afterTheCurfewItKnowsATearIsFullAgain() {
        val s = status()
        s.getJSONObject("settings").put("unlock_minutes", 20).put("curfew_start", "22:00").put("curfew_end", "06:00").put("time_zone", "UTC")
        val at = { h: Int, m: Int -> ZonedDateTime.of(2026, 12, 7, h, m, 0, 0, ZoneId.of("UTC")).toEpochSecond() }
        val g = Glance.of(s, null, curfew = false, released = false, now = at(21, 0))
        assertEquals(20, g.tearMinutes(at(21, 0)))
        assertEquals(8, g.tearMinutes(at(21, 52)))
        assertEquals(20, g.tearMinutes(g.curfewEndsAt!!))
    }

    @Test
    fun aSickDayThatHasTornItsMostAddsNothingUntilTheNextDay() {
        val s = status()
        s.getJSONObject("settings").put("unlock_minutes", 20).put("curfew_start", "22:00").put("curfew_end", "06:00").put("time_zone", "UTC")
        val now = ZonedDateTime.of(2026, 12, 7, 12, 0, 0, 0, ZoneId.of("UTC")).toEpochSecond()
        fun sent(left: Any?) = Glance.fromJson(Glance.of(s.put("sick_left", left ?: JSONObject.NULL), null, curfew = false, released = false, now = now).toJson())
        assertEquals(2, sent(2).sickLeft)
        assertEquals(20, sent(2).tearMinutes(now))
        assertEquals(0, sent(0).tearMinutes(now))
        // The watch's own clock says when that Day is over, with the phone away.
        assertEquals(20, sent(0).let { it.tearMinutes(it.curfewEndsAt!!) })
        // Not a sick Day, or a Ledger too old to say.
        assertNull(sent(null).sickLeft)
        s.remove("sick_left")
        assertNull(Glance.of(s, null, curfew = false, released = false, now = now).sickLeft)
    }
}
