package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Test

class TearTest {
    @Test
    fun theQuestionCanFollowTheUnlockBeforeReportingRuns() {
        val queued = mutableListOf<Runnable>()
        val events = mutableListOf<String>()
        Enforcer.afterTear(executor = { queued.add(it) }, applyNow = { events.add("apply") }) {
            events.add("pass")
        }
        events.add("question")
        assertEquals(listOf("apply", "question"), events)
        queued.single().run()
        assertEquals(listOf("apply", "question", "pass"), events)
    }
}
