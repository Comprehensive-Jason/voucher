package io.github.comprehensivejason.voucher

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PlansTest {
    @Test
    fun aReadingAtThePlaceOrWithinReachChecksIn() {
        assertTrue(Plans.reaches(0f, 5f))
        assertTrue(Plans.reaches(200f, 0f))
        // A rougher reading reaches as far as it could be off.
        assertTrue(Plans.reaches(260f, 80f))
    }

    @Test
    fun aReadingFarAwayOrTooRoughDoesNot() {
        // Across the bay: about 55 km.
        assertFalse(Plans.reaches(55_000f, 5f))
        assertFalse(Plans.reaches(206f, 5f))
        // Too rough to tell one block from the next, even if it lands on the place.
        assertFalse(Plans.reaches(0f, 400f))
    }
}
