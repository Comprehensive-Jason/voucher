package io.github.comprehensivejason.voucher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SitesTest {
    @Test
    fun hostFromAddressBarText() {
        assertEquals("youtube.com", Sites.host("youtube.com/watch?v=abc"))
        assertEquals("youtube.com", Sites.host("https://www.youtube.com/"))
        assertEquals("m.youtube.com", Sites.host("HTTPS://M.YouTube.com"))
        assertEquals("example.com", Sites.host("http://user@example.com:8080/a#b"))
        assertEquals("example.com", Sites.host(" example.com. "))
        assertEquals("192.168.1.1", Sites.host("192.168.1.1/admin"))
    }

    @Test
    fun noHostForSearchesAndBrowserPages() {
        assertNull(Sites.host(null))
        assertNull(Sites.host(""))
        assertNull(Sites.host("Search or type web address"))
        assertNull(Sites.host("cats"))
        assertNull(Sites.host("chrome://newtab"))
        assertNull(Sites.host("brave://settings"))
        assertNull(Sites.host("about:blank"))
        assertNull(Sites.host("file:///sdcard/a.html"))
    }

    @Test
    fun googlesOwnVideoPlayerCountsAsYouTube() {
        // Google Search plays a YouTube video inside its own page and marks it with an `sv` fragment.
        assertEquals("youtube.com", Sites.site(
            "https://www.google.com/search?newwindow=1&sca_esv=4ab5f995c79f2126&udm=vids&q=minecraft&biw=384#ip=1&sv=CAUSGQoINGMxOWRmNTESC2xENGhNMFA3aEJJGAAgzeyr8ghSAggB",
        ))
        assertEquals("youtube.com", Sites.site("google.com/search?q=bowline+knot&udm=7#sv=CAUSGQoIZDFiNDNiOTgSC1JoUzloRkxRbnU4GAAgkfHAqwNSAggB"))
        assertEquals("youtube.com", Sites.site("google.co.uk/search?q=knot#sv=CAUS"))
        assertEquals("youtube.com", Sites.site("google.com.au/search?q=knot#sv=CAUS"))
        assertEquals("youtube.com", Sites.site("google.de/search?q=knot#sv=CAUS"))
        assertEquals("youtube.com", Sites.site("google.cat/search?q=knot#sv=CAUS"))
        // Scheme, case, a port, userinfo, a trailing slash, and other fragment parameters around it.
        assertEquals("youtube.com", Sites.site("HTTPS://user@WWW.GOOGLE.COM:443/Search/?q=a#ip=1&sv=CAUSGQ&x=1"))
        assertEquals("youtube.com", Sites.site("google.com/search?q=a#sv=&ip=1&sv=CAUS"))
    }

    @Test
    fun googleImagesViewerStaysGoogle() {
        // Google Images uses the same `sv` parameter, with viewer kind 3 (seen in Chrome on a tablet).
        assertEquals("google.com", Sites.site(
            "google.com/search?q=bowline+knot&udm=2#sv=CAMSVxoyKhBlLUFpTmFGNXV5Sjh2bFRNMg5BaU5hRjV1eUo4dmxUTToOeWhFWHhTSTBkNUdKY00gBCoXCgFzEhBlLUFpTmFGNXV5Sjh2bFRNGAEwAUoECAEQAhgHIMaazc8CSggQAhgBIAIoAQ",
        ))
        // Lowercased base64 reads as another kind.
        assertEquals("google.com", Sites.site("google.com/search?q=a#sv=caus"))
        assertEquals("google.com", Sites.site("google.com/search?q=a#sv=CAU"))
        assertEquals("google.com", Sites.site("google.com/search?q=a#sv=%%%%"))
        // Padding leaves a single byte to read.
        assertEquals("google.com", Sites.site("google.com/search?q=a#sv=CA=="))
        assertEquals("google.com", Sites.site("google.com/search?q=a#sv=CA==foo"))
    }

    @Test
    fun aBlockedGoogleStaysBlockedWhileItsPlayerIsOpen() {
        val player = "google.com/search?q=a#sv=CAUS"
        assertEquals("youtube.com", Sites.blockingPage(player, listOf("youtube.com"), emptyList()))
        assertEquals("google.com", Sites.blockingPage(player, listOf("google.com"), emptyList()))
        assertNull(Sites.blockingPage(player, listOf("reddit.com"), emptyList()))
        assertEquals("google.com", Sites.blockingPage("google.com/search?q=a", listOf("google.com"), emptyList()))
        assertNull(Sites.blockingPage("google.com/search?q=a", listOf("youtube.com"), emptyList()))
        assertNull(Sites.blockingPage("cats", listOf("youtube.com"), emptyList()))
        assertNull(Sites.blockingPage(null, listOf("youtube.com"), emptyList()))
        assertEquals("youtube.com", Sites.blockingPage(player, listOf("youtube.com", "google.com"), emptyList()))
        assertEquals("google.com", Sites.blockingPage(player, listOf("google.com"), listOf("youtube.com")))
        assertNull(Sites.blockingPage(player, listOf("com"), listOf("google.com", "youtube.com")))
        assertEquals("google.co.uk", Sites.blockingPage("google.co.uk/search?q=a#sv=CAUS", listOf("google.co.uk"), emptyList()))
    }

    @Test
    fun otherGooglePagesStayGoogle() {
        assertEquals("google.com", Sites.site("google.com/search?q=bowline+knot+video&sei=0ZIra_q_FsnekPIP2vK5-Aw"))
        assertEquals("google.com", Sites.site("google.com/search?q=knot#ip=1"))
        assertEquals("google.com", Sites.site("google.com/search?q=knot#sv="))
        assertEquals("google.com", Sites.site("google.com/search?q=knot&sv=CAUS"))
        assertEquals("google.com", Sites.site("google.com/#sbfbu=1&pi="))
        assertEquals("google.com", Sites.site("google.com/search?q=knot&sv=CAUS#ip=1"))
        assertEquals("google.com", Sites.site("google.com/webhp#sv=CAUS"))
        assertEquals("google.com", Sites.site("google.com/search/howsearchworks#sv=CAUS"))
        assertEquals("google.com", Sites.site("google.com/search?q=a#foo=CAUS"))
        assertEquals("docs.google.com", Sites.site("docs.google.com/document/d/abc#sv=CAUS"))
        assertEquals("notgoogle.com", Sites.site("notgoogle.com/search#sv=CAUS"))
        assertEquals("youtube.com", Sites.site("youtube.com/watch?v=abc"))
        assertNull(Sites.site("cats"))
        assertNull(Sites.site(null))
    }

    @Test
    fun domainCoversSubdomainsOnly() {
        assertEquals("youtube.com", Sites.match("m.youtube.com", listOf("youtube.com")))
        assertEquals("youtube.com", Sites.match("youtube.com", listOf("youtube.com")))
        assertNull(Sites.match("notyoutube.com", listOf("youtube.com")))
        assertEquals("docs.google.com", Sites.match("docs.google.com", listOf("google.com", "docs.google.com")))
        assertEquals("youtube.com", Sites.domain("site:youtube.com"))
        assertNull(Sites.domain("com.android.chrome"))
    }

    @Test
    fun anAllowedSiteStaysOpenInsideABlockedOne() {
        val blocked = listOf("youtube.com")
        val allowed = listOf("music.youtube.com")
        assertEquals("youtube.com", Sites.blocking("m.youtube.com", blocked, allowed))
        assertNull(Sites.blocking("music.youtube.com", blocked, allowed))
        assertNull(Sites.blocking("x.music.youtube.com", blocked, allowed))
        assertNull(Sites.blocking("example.com", blocked, allowed))
        // A blocked entry more specific than the Allowed one wins again.
        assertEquals("live.music.youtube.com", Sites.blocking("live.music.youtube.com", blocked + "live.music.youtube.com", allowed))
    }

    private fun spans(marks: List<Sites.Mark>, start: Long, end: Long): List<Triple<String, Long, Long>> {
        val out = mutableListOf<Triple<String, Long, Long>>()
        Sites.split(marks, start, end) { h, a, b -> out.add(Triple(h, a, b)) }
        return out
    }

    @Test
    fun splitCarriesTheHostInAndCutsAtChanges() {
        val marks = listOf(Sites.Mark(0, "a.com"), Sites.Mark(150, "b.com"), Sites.Mark(170, null), Sites.Mark(300, "c.com"))
        assertEquals(listOf(Triple("a.com", 100L, 150L), Triple("b.com", 150L, 170L)), spans(marks, 100, 200))
        assertEquals(listOf(Triple("c.com", 310L, 400L)), spans(marks, 310, 400))
        assertEquals(emptyList<Triple<String, Long, Long>>(), spans(marks, 180, 290))
        assertEquals(emptyList<Triple<String, Long, Long>>(), spans(emptyList(), 0, 100))
    }

    private fun outside(marks: List<Sites.Mark>, start: Long, end: Long): List<Pair<Long, Long>> {
        val out = mutableListOf<Pair<Long, Long>>()
        Sites.outside(marks, start, end, { it.endsWith("youtube.com") }) { a, b -> out.add(a to b) }
        return out
    }

    @Test
    fun aBrowserKeepsOnlyItsTimeOutsideCountedSites() {
        val marks = listOf(
            Sites.Mark(0, "youtube.com"), Sites.Mark(150, "news.com"), Sites.Mark(170, null),
            Sites.Mark(200, "youtube.com"), Sites.Mark(220, "m.youtube.com"), Sites.Mark(250, "news.com"),
        )
        // A site showing before the stretch began, two counted sites in a row, and time on no site at all.
        assertEquals(listOf(150L to 200L, 250L to 300L), outside(marks, 100, 300))
        assertEquals(emptyList<Pair<Long, Long>>(), outside(marks, 200, 250))
        assertEquals(listOf(160L to 190L), outside(marks, 160, 190))
        assertEquals(listOf(160L to 200L), outside(marks, 160, 220))
        // No address bar read: all of it stays the browser's.
        assertEquals(listOf(100L to 300L), outside(emptyList(), 100, 300))
    }
}
