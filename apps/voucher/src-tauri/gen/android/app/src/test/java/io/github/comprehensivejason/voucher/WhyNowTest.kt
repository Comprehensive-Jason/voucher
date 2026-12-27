package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Test

class WhyNowTest {
    private fun top(vararg given: String) = WhyNow.top(given.toList()).map { it.label }

    @Test fun startsWithTheUsualThree() {
        assertEquals(listOf("Bored", "Tired", "Avoiding a task"), top())
    }

    @Test fun theMostGivenTakeThePlaces() {
        assertEquals(listOf("Anxious", "Waiting", "Habit"),
            top("bored", "waiting", "waiting", "habit", "habit", "anxious", "anxious", "tired"))
    }

    @Test fun oneNewAnswerTakesOnePlace() {
        assertEquals(listOf("Bored", "Tired", "Waiting"), top("waiting", "tired"))
    }

    @Test fun onATieTheLatestWins() {
        assertEquals(listOf("Bored", "Tired", "Waiting"), top("avoiding a task", "tired", "bored", "waiting"))
    }

    @Test fun buttonsKeepTheirPlacesWhenOnlyTheCountsChange() {
        assertEquals(top("bored", "tired", "waiting"), top("waiting", "waiting", "tired", "bored"))
    }

    @Test fun theKeptReasonAlwaysHasAPlace() {
        val given = listOf("bored", "bored", "tired", "tired", "waiting", "waiting", "habit")
        assertEquals(listOf("Tired", "Waiting", "Habit"), WhyNow.top(given, "habit").map { it.label })
    }

    @Test fun answersNoButtonHasAreIgnored() {
        assertEquals(top(), top("something else", "something else"))
    }
}
