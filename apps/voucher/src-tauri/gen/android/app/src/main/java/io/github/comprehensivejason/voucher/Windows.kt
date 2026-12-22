package io.github.comprehensivejason.voucher

/**
 * Pure window-list logic for [VoucherAccessibilityService]: finds any visible
 * blocked app across split-screen halves, floating windows, and
 * picture-in-picture, and decides what covering it takes, without counting
 * Voucher itself or the launcher.
 */
object Windows {
    /** One interactive window on screen, distilled from AccessibilityWindowInfo. */
    data class Entry(
        val pkg: String?,
        val isApplication: Boolean,
        val isActive: Boolean = false,
        val isPip: Boolean = false,
        /** The window's title, kept only when its contents can't be read (see [VoucherAccessibilityService]). */
        val title: String? = null,
    )

    /**
     * The blocked app to cover among visible [windows], or null if none is
     * showing. Keeps to [stay] (the app last covered) while it is still
     * visible, so a second blocked app doesn't take over mid-cover; otherwise
     * prefers an active blocked window. Voucher itself ([ownPackage]) and the
     * launcher ([homePackage]) never count, nor apps in [skip] while they are
     * in picture-in-picture. Falls back to [activePackage] when no blocked app
     * is listed and no listed window is the active one (its package could not
     * be read).
     */
    fun blockedPackage(
        windows: List<Entry>,
        blocked: Set<String>,
        ownPackage: String,
        homePackage: String? = null,
        activePackage: String? = null,
        stay: String? = null,
        skip: Set<String> = emptySet(),
    ): String? {
        if (blocked.isEmpty()) return null
        val apps = windows.filter { it.isApplication && it.pkg != null }
        if (apps.isEmpty()) {
            return activePackage?.takeIf { isBlockedApp(it, blocked, ownPackage, homePackage) }
        }
        val visibleBlocked = apps.filter { isBlockedApp(it.pkg!!, blocked, ownPackage, homePackage) && !(it.isPip && it.pkg in skip) }
        if (visibleBlocked.isEmpty() && apps.none { it.isActive }) {
            return activePackage?.takeIf { isBlockedApp(it, blocked, ownPackage, homePackage) }
        }
        return (visibleBlocked.firstOrNull { it.pkg == stay } ?: visibleBlocked.firstOrNull { it.isActive } ?: visibleBlocked.firstOrNull())?.pkg
    }

    /**
     * The blocked app a permission dialog's [title] asks for ("Allow Clock to
     * take pictures and record video?"), given every installed app's name in
     * [labels] (package to name). The name that comes first is the app
     * asking, as Android's own wording has it in every language: "Allow Maps
     * to access your contacts?" is Maps, not Contacts. Where two names start
     * there, the longer one, so "YouTube Music" isn't YouTube. Names count
     * only as whole words. Null if that app isn't blocked, or if another app
     * with the same name isn't.
     */
    fun askingApp(title: String, labels: Map<String, String>, blocked: Set<String>): String? {
        val found = labels.mapNotNull { (pkg, label) -> if (label.isBlank()) null else startOf(title, label)?.let { Triple(pkg, label, it) } }
        val first = found.minWithOrNull(compareBy({ it.third }, { -it.second.length })) ?: return null
        val same = found.filter { it.third == first.third && it.second.equals(first.second, ignoreCase = true) }.map { it.first }
        return same.sorted().firstOrNull()?.takeIf { same.all { it in blocked } }
    }

    private fun startOf(text: String, label: String) =
        Regex("(?<![\\p{L}\\p{N}])" + Regex.escape(label) + "(?![\\p{L}\\p{N}])", RegexOption.IGNORE_CASE).find(text)?.range?.first

    /** Whether [pkg] is a blocked app, never counting Voucher itself or the launcher. */
    fun isBlockedApp(
        pkg: String,
        blocked: Set<String>,
        ownPackage: String,
        homePackage: String? = null,
    ): Boolean = pkg != ownPackage && pkg != homePackage && pkg in blocked

    /**
     * Whether Voucher already covers [pkg] on its own: Voucher is the active
     * window and [pkg] is no longer visible in any application window. Used to
     * ignore late events from a covered app without skipping a split-screen or
     * pop-up half where [pkg] is still showing alongside Voucher.
     */
    fun alreadyCovered(
        windows: List<Entry>,
        activePackage: String?,
        ownPackage: String,
        pkg: String,
    ): Boolean {
        val apps = windows.filter { it.isApplication && it.pkg != null }
        if (apps.isEmpty()) return activePackage == ownPackage
        if (apps.any { it.pkg == pkg }) return false
        return voucherActive(windows, activePackage, ownPackage)
    }

    private fun voucherActive(windows: List<Entry>, activePackage: String?, ownPackage: String) =
        activePackage == ownPackage || windows.any { it.isApplication && it.isActive && it.pkg == ownPackage }

    /** The app named on another display, and whether this opening is new there. */
    data class Overlay(val pkg: String, val count: Boolean)

    /**
     * The overlays needed now, by display id. The result is also the next
     * look's memory: losing sight of an app or disconnecting its display ends
     * that opening. Display 0 stays with [decide].
     */
    fun overlays(
        previous: Map<Int, Overlay>,
        displays: Map<Int, List<Entry>>,
        blocked: Set<String>,
        ownPackage: String,
        homePackage: String?,
        secondaryHome: String? = null,
    ): Map<Int, Overlay> = buildMap {
        for ((id, windows) in displays) {
            if (id == 0) continue
            val last = previous[id]?.pkg
            val apps = windows.filterNot { it.pkg == "com.android.systemui" || it.pkg == secondaryHome }
            val pkg = blockedPackage(apps, blocked, ownPackage, homePackage, stay = last) ?: continue
            put(id, Overlay(pkg, count = pkg != last))
        }
    }

    /** How a blocked app gets covered. */
    enum class Way {
        /** Voucher's blocked screen opens over it, fullscreen. */
        COVER,
        /** Voucher sits in split screen or a window of its own: hop through a fullscreen task first. */
        HOP,
        /** It plays in picture-in-picture, which nothing covers: open the app itself so it fills the screen, then cover it. */
        EXPAND,
    }

    /** What to do for one look at the windows: nothing, or cover [pkg] the [way] given, counting an attempt if [count]. */
    data class Action(val pkg: String, val way: Way, val count: Boolean)

    /**
     * What blocking has done lately, carried from one look at the windows to
     * the next so each blocked opening is covered once and counted once,
     * however many window events it makes.
     */
    data class Memory(
        /** The app last covered, and when it was last counted. */
        val last: String? = null,
        val countedAt: Long = Long.MIN_VALUE / 2,
        /** Whether that app has stayed in sight since it was counted: one opening, however long covering it takes. */
        val inSight: Boolean = false,
        /** Until when a cover just asked for is still on its way, unless Voucher shows up first. */
        val pendingUntil: Long = Long.MIN_VALUE / 2,
        /** Hops tried for the app showing now, since a blocked app was last out of sight. */
        val hops: Int = 0,
        /** Apps already expanded out of their current picture-in-picture. */
        val expanded: Set<String> = emptySet(),
    )

    /** How long a cover may take to bring Voucher in front before another is asked for. */
    const val SETTLE_MS = 2_000L
    /** A repeat of the same app this soon after it was counted isn't a new opening. */
    const val COUNT_AGAIN_MS = 1_500L
    /** Hops tried before waiting for the windows to change: some never give Voucher the whole screen (DeX, desktop windows). */
    const val MAX_HOPS = 2

    /**
     * Decides, for one look at the [windows] at [now], whether to cover a
     * blocked app and how, and what to remember. [hint] is an app that just
     * opened, used when the window list doesn't show it yet;
     * [voucherInMultiWindow] whether Voucher's own screen is in split screen
     * or a window of its own.
     */
    fun decide(
        memory: Memory,
        now: Long,
        windows: List<Entry>,
        blocked: Set<String>,
        ownPackage: String,
        homePackage: String?,
        activePackage: String?,
        voucherInMultiWindow: Boolean,
        hint: String? = null,
    ): Pair<Action?, Memory> {
        val pip = windows.filter { it.isApplication && it.isPip }.mapNotNull { it.pkg }.toSet()
        // Out of picture-in-picture, an app may be expanded again next time it goes in.
        var next = memory.copy(expanded = memory.expanded intersect pip)
        val voucherWhole = voucherActive(windows, activePackage, ownPackage) && !voucherInMultiWindow
        // A cover on its way: wait for Voucher to fill the screen, or for the
        // time to run out. Voucher active in its half doesn't end the wait: a
        // hop is still on its way then, and its fullscreen step hides the app.
        if (now < next.pendingUntil) {
            if (!voucherWhole) return null to next
            next = next.copy(pendingUntil = Long.MIN_VALUE / 2)
        }
        // An app already expanded out of picture-in-picture is waited for, never chosen over another blocked app.
        val pkg = blockedPackage(windows, blocked, ownPackage, homePackage, activePackage, stay = next.last, skip = next.expanded)
            ?: hint?.takeIf { isBlockedApp(it, blocked, ownPackage, homePackage) && windows.none { w -> w.isApplication && w.pkg == it } }
            ?: return null to next.copy(hops = 0, inSight = false)
        if (pkg != next.last) next = next.copy(inSight = false)
        val inPip = pkg in pip
        // Voucher in front and whole covers everything but picture-in-picture,
        // even while the app's closing window is still listed. In split screen
        // an app not listed yet may be opening in the other half.
        val covered = (voucherWhole && !inPip) || (!voucherInMultiWindow && alreadyCovered(windows, activePackage, ownPackage, pkg))
        if (covered) return null to next.copy(inSight = false)
        val way = when {
            inPip && pkg in next.expanded -> return null to next
            inPip -> Way.EXPAND
            voucherInMultiWindow && next.hops >= MAX_HOPS -> return null to next
            voucherInMultiWindow -> Way.HOP
            else -> Way.COVER
        }
        val count = pkg != next.last || (!next.inSight && now - next.countedAt >= COUNT_AGAIN_MS)
        next = if (count) next.copy(last = pkg, countedAt = now, inSight = true) else next.copy(inSight = true)
        next = when (way) {
            Way.EXPAND -> next.copy(expanded = next.expanded + pkg)
            Way.HOP -> next.copy(hops = next.hops + 1, pendingUntil = now + SETTLE_MS)
            Way.COVER -> next.copy(pendingUntil = now + SETTLE_MS)
        }
        return Action(pkg, way, count) to next
    }
}
