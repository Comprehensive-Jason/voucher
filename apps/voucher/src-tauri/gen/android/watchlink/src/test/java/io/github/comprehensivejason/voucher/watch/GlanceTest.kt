package io.github.comprehensivejason.voucher.watch

import io.github.comprehensivejason.voucher.VoucherColors
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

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
        assertEquals("20 planned min", g.sources[2].left)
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
    }
}
