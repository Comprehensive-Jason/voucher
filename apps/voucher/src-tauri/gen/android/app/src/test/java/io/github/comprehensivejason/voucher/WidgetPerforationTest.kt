package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WidgetPerforationTest {
    /** The gap the layouts leave at each notch for [n] dashes in a Voucher [h] dp
     *  tall: the space between the notches, less the dashes and the 1 dp each gap
     *  between dashes starts with, shared by n + 1 weighted spacers. */
    private fun notchGap(h: Float, n: Int) = (h - 14 - 4 * n - (n - 1)) / (n + 1)

    @Test fun gapsStayNearFourDpAtEveryColumnSize() {
        // The column's Vouchers run from 56 dp to 140 dp tall.
        var h = 56f
        while (h <= 140f) {
            val n = VoucherWidget.dashes(h)
            val between = notchGap(h, n) + 1
            assertTrue("$h dp: $n dashes, $between dp apart", between >= 4f && between < 5.4f)
            h += 0.5f
        }
    }

    @Test fun aTallerVoucherGetsMoreDashes() {
        assertEquals(5, VoucherWidget.dashes(56f))
        assertEquals(10, VoucherWidget.dashes(96f))
        assertEquals(15, VoucherWidget.dashes(140f))
    }
}
