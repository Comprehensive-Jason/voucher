package io.github.comprehensivejason.voucher

/**
 * Pure window-list logic for [VoucherAccessibilityService]: finds any visible
 * blocked app across split-screen halves and floating windows, without
 * counting Voucher itself or the launcher.
 */
object Windows {
    /** One interactive window on screen, distilled from AccessibilityWindowInfo. */
    data class Entry(
        val pkg: String?,
        val isApplication: Boolean,
        val isActive: Boolean = false,
    )

    /**
     * The blocked app to cover among visible [windows], or null if none is
     * showing. Prefers an active blocked window when more than one is open.
     * Voucher itself ([ownPackage]) and the launcher ([homePackage]) never
     * count. Falls back to [activePackage] only when [windows] reports no
     * application window with a package name.
     */
    fun blockedPackage(
        windows: List<Entry>,
        blocked: Set<String>,
        ownPackage: String,
        homePackage: String? = null,
        activePackage: String? = null,
    ): String? {
        if (blocked.isEmpty()) return null
        val apps = windows.filter { it.isApplication && it.pkg != null }
        if (apps.isEmpty()) {
            return activePackage?.takeIf { isBlockedApp(it, blocked, ownPackage, homePackage) }
        }
        val visibleBlocked = apps.filter { isBlockedApp(it.pkg!!, blocked, ownPackage, homePackage) }
        return (visibleBlocked.firstOrNull { it.isActive } ?: visibleBlocked.firstOrNull())?.pkg
    }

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
        return activePackage == ownPackage || apps.any { it.isActive && it.pkg == ownPackage }
    }
}
