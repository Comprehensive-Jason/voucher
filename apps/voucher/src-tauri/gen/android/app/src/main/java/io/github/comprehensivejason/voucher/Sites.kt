package io.github.comprehensivejason.voucher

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
        val scheme = t.indexOf("://")
        if (scheme >= 0) {
            if (t.substring(0, scheme) !in setOf("http", "https")) return null
            t = t.substring(scheme + 3)
        }
        var authority = t.substringBefore('/').substringBefore('?').substringBefore('#').substringAfterLast('@')
        // A port goes; any other colon means a scheme without slashes ("about:blank").
        if (':' in authority) {
            val port = authority.substringAfter(':')
            if (port.any { !it.isDigit() }) return null
            authority = authority.substringBefore(':')
        }
        val host = authority.trimEnd('.').removePrefix("www.")
        return host.takeIf { HOST.matches(it) }
    }

    /**
     * The site an address bar's text shows: its [host], except that a
     * YouTube video Google Search plays inside its own results page counts
     * as youtube.com. The page stays on google.com, and Google marks the
     * player with an `sv` fragment parameter ("…/search?q=…#ip=1&sv=CAUS…"),
     * gone again once the player closes.
     */
    fun site(text: String?): String? {
        val raw = text ?: return null
        val host = host(raw) ?: return null
        return if (GOOGLE.matches(host) && googleVideo(raw)) "youtube.com" else host
    }

    /**
     * The domain in `blocked` that blocks the page an address bar's text
     * shows, or null: its [site] or, failing that, its own [host], so a
     * blocked google.com stays blocked while Google's video player is open.
     */
    fun blockingPage(text: String?, blocked: Collection<String>, allowed: Collection<String>): String? {
        val site = site(text) ?: return null
        return blocking(site, blocked, allowed)
            ?: host(text)?.takeIf { it != site }?.let { blocking(it, blocked, allowed) }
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

    private val SCHEME = Regex("""^[A-Za-z]+://""")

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
