package io.github.comprehensivejason.voucher

import java.net.URLDecoder
import java.util.Base64

/**
 * Site time: which site a browser showed, and when. The accessibility
 * service logs each change of host in a browser's address bar as a Mark; the
 * Enforcer lays the Marks over that browser's foreground spans from
 * UsageStats, so leaving the browser or turning the screen off ends site time
 * exactly as it ends app time. Only hosts are kept, never whole addresses.
 */
object Sites {
    /** How a source group names a site among its members: "site:youtube.com". */
    const val PREFIX = "site:"

    /** Browsers whose address bar is read: every Chrome and Brave release channel. */
    val BROWSERS = setOf(
        "com.android.chrome", "com.chrome.beta", "com.chrome.dev", "com.chrome.canary",
        "com.brave.browser", "com.brave.browser_beta", "com.brave.browser_nightly",
    )

    /** From `at` on, one browser showed `host`; null means no site (a search, a new tab, or unknown). */
    data class Mark(val at: Long, val host: String?)

    private val HOST = Regex("""^[\p{L}\p{N}-]+(\.[\p{L}\p{N}-]+)+$""")

    /**
     * The host in an address bar's text, lowercase and without "www.". The
     * bar often drops the scheme ("youtube.com/watch?v=…"). Null for a search,
     * a hint, or a browser page such as chrome://newtab or about:blank.
     */
    fun host(text: String?): String? {
        var t = text?.trim()?.lowercase() ?: return null
        if (t.isEmpty() || t.any { it.isWhitespace() }) return null
        // A scheme only at the start: a "://" further on is inside the address ("…?u=https://…").
        SCHEME.find(t)?.let { scheme ->
            if (scheme.value.removeSuffix("://") !in setOf("http", "https")) return null
            t = t.substring(scheme.value.length)
        }
        var authority = t.substringBefore('/').substringBefore('?').substringBefore('#').substringAfterLast('@')
        // A port goes; any other colon means a scheme without slashes ("about:blank").
        if (':' in authority) {
            val port = authority.substringAfter(':')
            if (port.any { !it.isDigit() }) return null
            authority = authority.substringBefore(':')
        }
        val host = authority.trimEnd('.').removePrefix("www.")
        // No real host is longer (DNS caps it at 253), and the check spares HOST's regex a very long text.
        return host.takeIf { it.length <= 253 && HOST.matches(it) }
    }

    /**
     * The entry that blocks YouTube videos a search engine plays inside its
     * own results page, which stays on the engine's own host.
     */
    const val IN_SEARCH = "search:youtube"

    /**
     * The site an address bar's text shows, for site time: its [host],
     * except that a YouTube video played inside search results ([inSearch])
     * counts as youtube.com, since that is what is being watched.
     */
    fun site(text: String?): String? {
        val raw = text ?: return null
        val host = host(raw) ?: return null
        return if (inSearch(raw, host)) "youtube.com" else host
    }

    /**
     * What may block the page an address bar's text shows, most specific
     * first: [IN_SEARCH] while a search engine plays YouTube in its results,
     * then the page's own [host], so a blocked google.com stays blocked
     * while the player is open.
     */
    fun keys(text: String?): List<String> {
        val raw = text ?: return emptyList()
        val host = host(raw) ?: return emptyList()
        return if (inSearch(raw, host)) listOf(IN_SEARCH, host) else listOf(host)
    }

    /** The entry in `blocked` that blocks the page an address bar's text shows, or null: the first of its [keys] blocked. */
    fun blockingPage(text: String?, blocked: Collection<String>, allowed: Collection<String>): String? =
        keys(text).firstNotNullOfOrNull { blocking(it, blocked, allowed) }

    /**
     * Whether a search engine is playing a YouTube video inside its own
     * results page. Google marks its player with an `sv` fragment parameter
     * ("…/search?q=…#ip=1&sv=CAUS…"); DuckDuckGo names the video in an `iai`
     * query parameter ("/?q=…&ia=videos&iai=https%3A%2F%2Fwww.youtube.com%2Fwatch…"),
     * and Yahoo's video search in `rurl` ("/search/video?p=…&rurl=https%3A%2F%2Fwww.youtube.com…").
     * All are gone again once the player closes.
     */
    private fun inSearch(text: String, host: String): Boolean = when {
        GOOGLE.matches(host) -> googleVideo(text)
        host == "duckduckgo.com" -> namesYouTube(text, "", "iai")
        matches(host, "video.search.yahoo.com") -> namesYouTube(text, "search/video", "rurl")
        else -> false
    }

    /**
     * Whether an address on `path` has a query parameter `key` holding a
     * YouTube video's address. DuckDuckGo Images opens its pictures with
     * the same `iai` parameter, holding the picture's address, so only one
     * on YouTube counts.
     */
    private fun namesYouTube(text: String, path: String, key: String): Boolean {
        val t = text.trim().replaceFirst(SCHEME, "")
        val on = t.substringBefore('#').substringBefore('?').substringAfter('/', "").trimEnd('/')
        if (!on.equals(path, ignoreCase = true)) return false
        return t.substringBefore('#').substringAfter('?', "").split('&').any { p ->
            if (!p.substringBefore('=').equals(key, ignoreCase = true) || '=' !in p) return@any false
            val video = runCatching { URLDecoder.decode(p.substringAfter('='), Charsets.UTF_8) }.getOrNull()
                ?: return@any false
            // Only its authority, without any user part: the rest may hold spaces, which host() refuses.
            val head = SCHEME.find(video)?.value.orEmpty()
            val authority = video.substring(head.length).removePrefix("//").takeWhile { it !in "/?#\\" }.substringAfterLast('@')
            val site = host(head + authority) ?: return@any false
            matches(site, "youtube.com") || matches(site, "youtu.be")
        }
    }

    /**
     * Whether a Google address shows Search's own video player. `sv` holds a
     * protobuf in base64 whose first field is the viewer's kind: 5 for a
     * video ("CAUS…"), 3 for Google Images ("CAMS…"), which uses the same
     * parameter and isn't YouTube. Its case is kept, since base64 needs it.
     */
    private fun googleVideo(text: String): Boolean {
        val t = text.trim().replaceFirst(SCHEME, "")
        if ('#' !in t) return false
        val path = t.substringBefore('#').substringBefore('?').substringAfter('/', "").trimEnd('/')
        if (!path.equals("search", ignoreCase = true)) return false
        return t.substringAfter('#').split('&').any { p ->
            p.substringBefore('=').equals("sv", ignoreCase = true) && '=' in p && viewerKind(p.substringAfter('=')) == 5
        }
    }

    /** The first field of an `sv` value, read from its first four base64 characters; null if it isn't one. */
    private fun viewerKind(sv: String): Int? {
        if (sv.length < 4) return null
        val bytes = runCatching { Base64.getDecoder().decode(sv.take(4).replace('-', '+').replace('_', '/')) }.getOrNull()
            ?: return null
        // Field 1 as a varint is the tag byte 0x08, then the value.
        return if (bytes.size >= 2 && bytes[0].toInt() == 0x08) bytes[1].toInt() else null
    }

    /** Google Search's own hosts: google.com, google.de, google.cat, google.co.uk, google.com.au. */
    private val GOOGLE = Regex("""^google\.(com|cat|[a-z]{2}|co\.[a-z]{2}|com\.[a-z]{2})$""")

    private val SCHEME = Regex("""^[A-Za-z][A-Za-z0-9+.-]*://""")

    /** The domain a group member names, or null for an app. */
    fun domain(member: String): String? = if (member.startsWith(PREFIX)) member.removePrefix(PREFIX) else null

    /** A domain covers itself and every subdomain. */
    fun matches(host: String, domain: String) = host == domain || host.endsWith(".$domain")

    /** The most specific of `domains` covering `host`, or null if none does. */
    fun match(host: String, domains: Collection<String>): String? =
        domains.filter { matches(host, it) }.maxByOrNull { it.length }

    /**
     * The domain in `blocked` that blocks `host`, or null: the most specific
     * entry covering it among `blocked` and the Allowed sites (`allowed`)
     * wins, so music.youtube.com stays open inside youtube.com.
     */
    fun blocking(host: String, blocked: Collection<String>, allowed: Collection<String>): String? {
        val block = match(host, blocked) ?: return null
        val allow = match(host, allowed)
        return if (allow != null && allow.length > block.length) null else block
    }

    /**
     * Calls `span` for each part of [start, end) one browser spent on a site,
     * given that browser's Marks, oldest first. The Mark before `start` says
     * what the browser showed when it came to the front.
     */
    fun split(marks: List<Mark>, start: Long, end: Long, span: (String, Long, Long) -> Unit) {
        var host: String? = null
        var since = start
        for (m in marks) {
            if (m.at <= start) { host = m.host; continue }
            if (m.at >= end) break
            host?.let { if (m.at > since) span(it, since, m.at) }
            host = m.host
            since = m.at
        }
        host?.let { if (end > since) span(it, since, end) }
    }

    /**
     * Calls `span` for each part of [start, end) one browser did not spend on
     * a site `counted` accepts, given its Marks as [split] takes them.
     */
    fun outside(marks: List<Mark>, start: Long, end: Long, counted: (String) -> Boolean, span: (Long, Long) -> Unit) {
        var since = start
        split(marks, start, end) { host, a, b ->
            if (counted(host)) {
                if (a > since) span(since, a)
                since = b
            }
        }
        if (end > since) span(since, end)
    }
}
