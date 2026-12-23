package io.github.comprehensivejason.voucher

import android.accessibilityservice.AccessibilityService
import android.app.ActivityOptions
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Display
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo

/**
 * Voucher's blocking on Android (ADR 0012, in place of Device Owner).
 *
 * - **Apps:** when a blocked app is visible in any application window
 *   (fullscreen, split screen, or floating), Voucher's blocked screen opens
 *   fullscreen over it on the main display. On another display a plain
 *   overlay covers just that display until the app is gone or allowed.
 * - **Sites:** it reads the address bar of Chrome and Brave, and the header of
 *   a page previewed from a link's menu, in every browser on screen. A blocked
 *   site is left (Back, or the preview's Close; in a browser without focus,
 *   its new tab page) and the blocked screen opens; any other change of host
 *   in the browser in front is logged for site time (see Sites). A YouTube
 *   video Google Search plays inside its own page counts as youtube.com.
 * - **Its own settings:** once Voucher has seen all four of its permissions
 *   on (see [Store.armed]), Voucher's App info, its
 *   Accessibility page, and its device admin page send you home with a note
 *   that releasing the device waits for the Morning boundary (see [Guard]).
 *
 * The Enforcer decides what is blocked and calls [recheck] when that changes,
 * so an app already open when an Unlock runs out is closed then too.
 *
 * It also notes every tap, scroll, and bit of typing, so Focused time stops
 * counting when nobody is at the phone (see [Presence]), and when the phone
 * plays sound, so a focus app read aloud out of sight counts (see
 * [Listening]); it never learns what plays or from which app. Safe mode turns
 * this service off with every other downloaded app, which is the
 * way out if it ever misbehaves.
 */
class VoucherAccessibilityService : AccessibilityService() {
    private val main = Handler(Looper.getMainLooper())
    private var lastReadAt = 0L
    private var readPending = false
    private val readLater = Runnable { readPending = false; readAddressBar() }
    /** The host last logged per browser, so only changes are written. */
    private val shown = mutableMapOf<String, String?>()
    /** Each browser's last unblocked page's own host, when [shown] names another site for it (Google's video player). */
    private val underneath = mutableMapOf<String, String?>()

    /** When each site was last blocked, so one opening isn't counted twice. */
    private val blockedAt = HashMap<String, Long>()
    /** The last permission question and every installed app's name then (see [askingApp]), so names are read once per question. */
    private var lastAsked: Pair<String, Map<String, String>>? = null
    /** What blocking apps has done lately (see [Windows.decide]). */
    private var covering = Windows.Memory()
    private val otherDisplays by lazy {
        DisplayCovers(this) { pkg, label ->
            val options = ActivityOptions.makeBasic().setLaunchDisplayId(Display.DEFAULT_DISPLAY)
            showBlocked(blockedRoute(pkg, label), after = 0, options = options)
        }
    }
    /** Each app window's package, by window id: a window's app never changes, and asking for it costs a call into that app. */
    private val packagesById = HashMap<Int, String>()
    private val scanLater = Runnable { scan() }
    /** Looks again when a cover asked for has had its time to show up. */
    private val settleLater = Runnable { scan() }
    private var cachedHome: String? = null
    private var cachedSecondaryHome: String? = null
    private var cachedHomeAt = 0L
    private var lastGuardAt = 0L
    private var lastSettingsReadAt = 0L

    /** The stretches someone was here, kept in memory and saved at most every 30 seconds. */
    private var presence = emptyList<Presence.Window>()
    private var touches = emptyList<Presence.Window>()
    private var savedPresenceTo = 0L

    /** The stretches sound played, noted every 30 seconds while it plays. */
    private var sound = emptyList<Presence.Window>()
    private var playing = false
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    /** Every 30 seconds while playing: still playing? A pause can land before Android stops counting the stream. */
    // Found stopped: it stopped at the last note, not now, so nothing more is noted.
    private val stillPlaying = Runnable { if (audio.isMusicActive) notePlaying() else playing = false }
    private val playback = object : AudioManager.AudioPlaybackCallback() {
        // Any player starting, pausing, or stopping lands here; media and read-aloud play on the music stream.
        override fun onPlaybackConfigChanged(configs: MutableList<AudioPlaybackConfiguration>) = soundChanged(audio.isMusicActive)
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        instance = this
        otherDisplays.start(main)
        presence = Store.presence(this)
        touches = Store.touches(this)
        // From the first time on: time while this is off later counts only its first 3 minutes.
        if (Store.presenceSince(this) == null) Store.setPresenceSince(this, System.currentTimeMillis())
        sound = Store.sound(this)
        audio.registerAudioPlaybackCallback(playback, main)
        soundChanged(audio.isMusicActive)
        // What the browsers showed while this was off is unknown.
        endSites()
        checkFront()
    }

    override fun onUnbind(intent: Intent?): Boolean {
        instance = null
        otherDisplays.stop()
        main.removeCallbacksAndMessages(null)
        Store.setPresence(this, presence)
        Store.setTouches(this, touches)
        audio.unregisterAudioPlaybackCallback(playback)
        if (playing) noteSound()
        playing = false
        endSites()
        covering = Windows.Memory()
        packagesById.clear()
        return super.onUnbind(intent)
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        val type = event.eventType
        // Windows opening, closing, moving, or going in or out of
        // picture-in-picture: look at them all once the burst settles. A new
        // title or accessibility focus changes nothing on screen.
        if (type == AccessibilityEvent.TYPE_WINDOWS_CHANGED) {
            if (event.windowChanges and UNSEEN_CHANGES.inv() != 0 || event.windowChanges == 0) scanSoon()
            return
        }
        val pkg = event.packageName?.toString() ?: return
        // Inputs only say someone is here; blocking and site time go on window and content changes, as before.
        if (type in INPUTS) return noteInput()
        // Cover an opening on the main display at once, before the burst settles.
        if (type == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED && Windows.isBlockedApp(pkg, Store.blockedApps(this), packageName, homePackage())) {
            // A hint from another display would open Voucher on the phone.
            if (event.displayId == Display.DEFAULT_DISPLAY) scan(hint = pkg) else scanSoon()
            return
        }
        if (pkg in Sites.BROWSERS) browserChanged()
        if (pkg in Guard.PACKAGES && Store.guarded(this)) settingsChanged(type)
    }

    /** Someone touched or typed: they are here for at least the next 3 minutes. */
    private fun noteInput() {
        val before = presence
        val now = System.currentTimeMillis()
        presence = Presence.add(presence, now)
        touches = Presence.add(touches, now, Presence.TOUCH_MS)
        val last = presence.last()
        if (presence.size != before.size || last.to - savedPresenceTo >= 30_000) {
            Store.setPresence(this, presence)
            touches = touches.filter { it.to >= now - Store.WINDOWS_KEPT_MS }
            Store.setTouches(this, touches)
            savedPresenceTo = last.to
        }
    }

    /** Sound started or stopped playing, from any app. */
    private fun soundChanged(now: Boolean) {
        if (now == playing) return
        playing = now
        main.removeCallbacks(stillPlaying)
        // Playing notes now and again every 30 seconds; stopping notes the moment it stopped.
        if (now) notePlaying() else noteSound()
    }

    private fun notePlaying() {
        noteSound()
        main.postDelayed(stillPlaying, Listening.TICK_MS)
    }

    private fun noteSound() {
        sound = Listening.extend(sound, System.currentTimeMillis())
        Store.setSound(this, sound)
    }

    /**
     * The windows on each display, distilled for [Windows]. Only app windows:
     * the status bar, navigation bar, keyboard, and split divider never
     * matter. Each window's package is asked for once, without its contents.
     */
    private fun visibleWindows(): Map<Int, List<Windows.Entry>> = runCatching {
        val displays = windowsOnAllDisplays
        val seen = mutableSetOf<Int>()
        val result = mutableMapOf<Int, List<Windows.Entry>>()
        for (i in 0 until displays.size()) {
            result[displays.keyAt(i)] = displays.valueAt(i).mapNotNull { w ->
                if (w.type != AccessibilityWindowInfo.TYPE_APPLICATION) return@mapNotNull null
                if (w.id >= 0) seen.add(w.id)
                val pkg = packagesById[w.id]
                    ?: runCatching { w.getRoot(AccessibilityNodeInfo.FLAG_PREFETCH_ANCESTORS)?.packageName?.toString() }.getOrNull()
                        ?.also { if (w.id >= 0) packagesById[w.id] = it }
                Windows.Entry(
                    pkg = pkg, isApplication = true, isActive = w.isActive, isPip = w.isInPictureInPictureMode,
                    title = if (pkg == null) w.title?.toString() else null,
                )
            }
        }
        packagesById.keys.retainAll(seen)
        result
    }.getOrDefault(emptyMap())

    private fun homePackage(): String? {
        val now = SystemClock.uptimeMillis()
        if (cachedHomeAt != 0L && now - cachedHomeAt < HOME_CACHE_MS) return cachedHome
        cachedHomeAt = now
        cachedHome = resolveHome(Intent.CATEGORY_HOME)
        cachedSecondaryHome = resolveHome(Intent.CATEGORY_SECONDARY_HOME)
        return cachedHome
    }

    private fun resolveHome(category: String): String? = runCatching {
        packageManager.resolveActivity(
            Intent(Intent.ACTION_MAIN).addCategory(category),
            PackageManager.MATCH_DEFAULT_ONLY,
        )?.activityInfo?.packageName
    }.getOrNull()

    /** Looks at the windows once a burst of window changes has settled. */
    private fun scanSoon() {
        main.removeCallbacks(scanLater)
        main.postDelayed(scanLater, SCAN_DELAY_MS)
    }

    /**
     * Updates the covers on other displays, then looks at the main display
     * (see [Windows.decide]). [hint] is an app that just opened there.
     * True if the main display needed a cover.
     * A look already set for when a burst settles is kept: this one may
     * have come too early to see the app's window.
     */
    private fun scan(hint: String? = null): Boolean {
        val now = SystemClock.uptimeMillis()
        val blocked = Store.blockedApps(this)
        val displays = if (blocked.isEmpty()) emptyMap() else visibleWindows()
        val home = homePackage()
        otherDisplays.update(displays, blocked, home, cachedSecondaryHome)
        val entries = displays[Display.DEFAULT_DISPLAY].orEmpty()
        // Android's active window can be on a different display.
        val active = entries.firstOrNull { it.isActive }?.pkg
            ?: if (blocked.isEmpty()) null else rootInActiveWindow?.takeIf { root ->
                val id = root.window?.displayId
                id == Display.DEFAULT_DISPLAY || (id == null && displays.keys.all { it == Display.DEFAULT_DISPLAY })
            }?.packageName?.toString()
        val asked = hint ?: entries.firstOrNull { it.isActive && it.pkg == null }?.title?.let { askingApp(it, blocked) }
        val (action, memory) = Windows.decide(
            covering, now, entries, blocked, packageName, home, active,
            MainActivity.isInMultiWindow(), asked,
        )
        covering = memory
        // A cover on its way that never shows gets asked for again, even if no window changes meanwhile.
        main.removeCallbacks(settleLater)
        if (memory.pendingUntil > now) main.postDelayed(settleLater, memory.pendingUntil - now + 1)
        action ?: return false
        cover(action)
        return true
    }

    /**
     * The app named in the [title] of a window in front whose contents
     * Android keeps from this service, as a permission dialog's: "Allow
     * Clock to take pictures and record video?" (see [Windows.askingApp]).
     * The dialog opens in that app's own screen and hides it from the window
     * list, so it would show until answered. Every installed app's name is
     * read, once per question, so an allowed app whose question names a
     * blocked one ("Allow Maps to access your contacts?") is told apart.
     */
    private fun askingApp(title: String, blocked: Set<String>): String? {
        val labels = lastAsked?.takeIf { it.first == title }?.second ?: runCatching {
            packageManager.getInstalledApplications(PackageManager.ApplicationInfoFlags.of(0))
                .associate { it.packageName to packageManager.getApplicationLabel(it).toString() }
        }.getOrDefault(emptyMap()).also { lastAsked = title to it }
        return Windows.askingApp(title, labels, blocked)
    }

    /** Looks at every visible app and browser (and the active settings page), as if it had just opened. */
    private fun checkFront() {
        if (scan()) return
        val pkg = rootInActiveWindow?.packageName?.toString()
        if (pkg in Guard.PACKAGES && Store.guarded(this) && checkSettings()) return
        readAddressBar()
    }

    /**
     * Opens Voucher's blocked screen over a blocked app, filling the whole
     * display even when the app is in split screen or a floating window. Not
     * by pressing Home first: a video app takes Home as leaving and starts
     * picture-in-picture. If Voucher itself sits in split screen or a window
     * of its own, it hops through [SplitExitActivity], which ends the split
     * without destroying [MainActivity] or pressing Home. An app already in
     * picture-in-picture, which nothing covers, is opened first so it fills
     * the screen, and covered as it does.
     */
    private fun cover(action: Windows.Action) {
        val pkg = action.pkg
        val label = appLabel(pkg)
        if (action.count) Store.countAttempt(this, Enforcer.tickless(this, Store.lastStatus(this)), pkg)
        val route = blockedRoute(pkg, label)
        when (action.way) {
            Windows.Way.COVER -> showBlocked(route, after = 0)
            // SplitExitActivity sets the route as it hands off, so a hop cut short leaves none behind.
            Windows.Way.HOP -> {
                startActivity(
                    Intent(this, SplitExitActivity::class.java)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
                        .putExtra("route", route),
                )
            }
            Windows.Way.EXPAND -> packageManager.getLaunchIntentForPackage(pkg)?.let { open ->
                runCatching { startActivity(open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION)) }
            }
        }
    }

    private fun blockedRoute(pkg: String, label: String) =
        "/blocked?pkg=${Uri.encode(pkg)}&label=${Uri.encode(label)}"

    /**
     * Leaves a blocked site and opens the blocked screen for it. A preview
     * is closed with its own Close button; a tab goes Back, which keeps the
     * browser usable.
     */
    private fun leaveSite(browser: String, domain: String, close: AccessibilityNodeInfo? = null) {
        if (recentlyBlocked(Sites.PREFIX + domain)) return
        Store.countAttempt(this, Enforcer.tickless(this, Store.lastStatus(this)), Sites.PREFIX + domain)
        if (close?.performAction(AccessibilityNodeInfo.ACTION_CLICK) != true) performGlobalAction(GLOBAL_ACTION_BACK)
        showBlockedWhole(siteRoute(browser, domain))
    }

    private fun siteRoute(browser: String, domain: String) = "/blocked?pkg=${Uri.encode(browser)}&label=${Uri.encode(domain)}&site=1"

    /**
     * [showBlocked], but if Voucher itself sits in split screen or a window
     * (beside the browser), through [SplitExitActivity] as [cover] does, so
     * the blocked screen fills the display rather than Voucher's own half.
     */
    private fun showBlockedWhole(route: String) {
        if (!MainActivity.isInMultiWindow()) return showBlocked(route)
        // SplitExitActivity sets the route as it hands off, so a hop cut short leaves none behind.
        main.postDelayed({
            startActivity(
                Intent(this, SplitExitActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
                    .putExtra("route", route),
            )
        }, 400)
    }

    private fun recentlyBlocked(what: String): Boolean {
        val now = SystemClock.uptimeMillis()
        blockedAt.values.removeAll { now - it >= 1500 }
        if (what in blockedAt) return true
        blockedAt[what] = now
        return false
    }

    /**
     * Opens Voucher at [route], once the Home or Back just pressed has landed:
     * Android carries those out a moment later, and opened at once, Voucher's
     * screen ends up behind the home screen (seen on the emulator). With
     * nothing pressed, [after] is 0. It opens as no tap of the person's, so
     * the app it covers isn't told they're leaving (which starts
     * picture-in-picture).
     */
    private fun showBlocked(route: String, after: Long = 400, options: ActivityOptions? = null) {
        Store.setPendingRoute(this, route)
        main.postDelayed({
            Store.setPendingRoute(this, route)
            startActivity(Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
                .putExtra("route", route), options?.toBundle())
        }, after)
    }

    /**
     * Settings changed. Its pages fill in over several events, so the window
     * is read at most twice a second, with the last of a burst held back.
     */
    private fun settingsChanged(type: Int) {
        if (type != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED && type != AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED) return
        val wait = lastSettingsReadAt + 500 - SystemClock.uptimeMillis()
        if (wait <= 0) {
            checkSettings()
            return
        }
        main.removeCallbacks(settingsLater)
        main.postDelayed(settingsLater, wait)
    }
    private val settingsLater = Runnable { checkSettings() }

    /** If the page in front is one of Voucher's own settings pages, goes home and explains. True if it is. */
    private fun checkSettings(): Boolean {
        lastSettingsReadAt = SystemClock.uptimeMillis()
        val root = rootInActiveWindow ?: return false
        if (root.packageName?.toString() !in Guard.PACKAGES) return false
        if (!Guard.isOwnPage(root.packageName.toString(), texts(root), Guard.words(this))) return false
        val now = SystemClock.uptimeMillis()
        if (now - lastGuardAt < 1500) return true
        lastGuardAt = now
        performGlobalAction(GLOBAL_ACTION_HOME)
        showBlocked("/locked")
        return true
    }

    /** The text on screen, from the first few hundred nodes so a long page costs little. */
    private fun texts(root: AccessibilityNodeInfo): List<String> {
        val out = mutableListOf<String>()
        val queue = ArrayDeque(listOf(root))
        var seen = 0
        while (queue.isNotEmpty() && seen++ < 400) {
            val node = queue.removeFirst()
            node.text?.toString()?.takeIf { it.isNotBlank() }?.let(out::add)
            node.contentDescription?.toString()?.takeIf { it.isNotBlank() }?.let(out::add)
            for (i in 0 until node.childCount) node.getChild(i)?.let { queue.addLast(it) }
        }
        return out
    }

    /**
     * A browser's window changed. Content changes come many times a second
     * while a page loads, so the address bar is read at most once a second,
     * with one read held back for the end of a burst.
     */
    private fun browserChanged() {
        val wait = lastReadAt + 1000 - SystemClock.uptimeMillis()
        if (wait <= 0) return readAddressBar()
        if (!readPending) {
            readPending = true
            main.postDelayed(readLater, wait)
        }
    }

    /**
     * Reads every browser on screen: the one in front, and any without
     * focus, as in the other half of a split screen.
     */
    private fun readAddressBar() {
        lastReadAt = SystemClock.uptimeMillis()
        val root = rootInActiveWindow
        val pkg = root?.packageName?.toString()
        if (root != null && pkg in Sites.BROWSERS) readFront(root, pkg!!)
        if (Store.enforcedSites(this).isEmpty()) return
        // Every one is left, but the blocked screen opens once.
        browsersWithoutFocus().mapNotNull { (other, browser) -> leaveWithoutFocus(other, browser) }
            .firstOrNull()?.let(::showBlockedWhole)
    }

    /**
     * Leaves a blocked site, or logs the host the browser in front shows: a
     * page previewed over the tab if there is one, else the address bar.
     */
    private fun readFront(root: AccessibilityNodeInfo, pkg: String) {
        // A preview covers the tab, whose address bar still shows the page under it.
        preview(root, pkg)?.let { (origin, close) ->
            val text = origin.text?.toString()
            val host = Sites.site(text)
            val blocked = Sites.blockingPage(text, Store.enforcedSites(this), Store.allowedSites(this))
            if (blocked != null) {
                log(pkg, null)
                leaveSite(pkg, blocked, close)
            } else log(pkg, host, Sites.host(text))
            return
        }
        // No bar, as in full-screen video: the page, and so the host, is
        // unchanged. One that became blocked while it played (an Unlock
        // ended) is left all the same.
        val bar = addressBar(root, pkg) ?: run {
            val blocked = shown[pkg]?.let { Sites.blocking(it, Store.enforcedSites(this), Store.allowedSites(this)) }
                ?: underneath[pkg]?.let { Sites.blocking(it, Store.enforcedSites(this), Store.allowedSites(this)) }
            if (blocked != null) {
                log(pkg, null)
                leaveSite(pkg, blocked)
            }
            return
        }
        // While it is being typed in, the bar shows the typing, not the page.
        if (bar.isFocused) return
        val text = if (bar.isShowingHintText) null else bar.text?.toString()
        val host = Sites.site(text)
        val blocked = Sites.blockingPage(text, Store.enforcedSites(this), Store.allowedSites(this))
        if (blocked != null) {
            // Time on a blocked page isn't time on the site.
            log(pkg, null)
            leaveSite(pkg, blocked)
            return
        }
        log(pkg, host, Sites.host(text))
    }

    /**
     * Browser windows on screen without focus, with their contents. Each
     * window's package is asked for once, without its contents (as in
     * [visibleWindows]); only browsers' contents are fetched.
     */
    private fun browsersWithoutFocus(): List<Pair<AccessibilityNodeInfo, String>> = runCatching {
        val all = windowsOnAllDisplays
        packagesById.keys.retainAll((0 until all.size()).flatMap { i -> all.valueAt(i).map { it.id } }.toSet())
        // Only the main display: browsers on another display are not read.
        windows.filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION && !it.isActive && !it.isFocused }.mapNotNull { w ->
            val known = w.id >= 0
            val pkg = (if (known) packagesById[w.id] else null)
                ?: runCatching { w.getRoot(AccessibilityNodeInfo.FLAG_PREFETCH_ANCESTORS)?.packageName?.toString() }.getOrNull()
                    ?.also { if (known) packagesById[w.id] = it }
            if (pkg !in Sites.BROWSERS) return@mapNotNull null
            w.root?.let { it to pkg!! }
        }
    }.getOrDefault(emptyList())

    /**
     * A blocked site in a browser without focus. Back would go to the app
     * that has focus, so a preview is closed with its own Close button, and
     * a tab is taken to the new tab page by the browser's own address bar.
     * Its time isn't logged: only the browser in front counts as being read.
     * The blocked screen's route, if this site wasn't just counted; the
     * caller opens it, once for every browser.
     */
    private fun leaveWithoutFocus(root: AccessibilityNodeInfo, pkg: String): String? {
        val blocked = preview(root, pkg)?.let { (origin, close) ->
            val site = Sites.blockingPage(origin.text?.toString(), Store.enforcedSites(this), Store.allowedSites(this))
                ?: return null
            close?.performAction(AccessibilityNodeInfo.ACTION_CLICK)
            site
        } ?: run {
            val bar = addressBar(root, pkg) ?: return null
            if (bar.isFocused || bar.isShowingHintText) return null
            val site = Sites.blockingPage(bar.text?.toString(), Store.enforcedSites(this), Store.allowedSites(this)) ?: return null
            sendAway(bar, pkg)
            site
        }
        if (recentlyBlocked(Sites.PREFIX + blocked)) return null
        Store.countAttempt(this, Enforcer.tickless(this, Store.lastStatus(this)), Sites.PREFIX + blocked)
        return siteRoute(pkg, blocked)
    }

    /** Opens the new tab page from a browser's address bar, as if it had been typed. */
    private fun sendAway(bar: AccessibilityNodeInfo, pkg: String) {
        val page = if (pkg.startsWith("com.brave")) "brave://newtab" else "chrome://newtab"
        // Clicked first, as a tap would: the bar takes typing only once it is open for editing.
        bar.performAction(AccessibilityNodeInfo.ACTION_CLICK)
        bar.refresh()
        val text = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, page) }
        if (bar.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, text)) {
            bar.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
        }
    }

    /**
     * Chromium's address bar, which Brave keeps: `<pkg>:id/url_bar`. Failing
     * that, a field named like an address bar near the top of the window,
     * looked for among the first few hundred nodes so a long page costs little.
     */
    private fun addressBar(root: AccessibilityNodeInfo, pkg: String): AccessibilityNodeInfo? {
        root.findAccessibilityNodeInfosByViewId("$pkg:id/url_bar").firstOrNull()?.let { return it }
        val queue = ArrayDeque(listOf(root))
        var seen = 0
        while (queue.isNotEmpty() && seen++ < 300) {
            val node = queue.removeFirst()
            val id = node.viewIdResourceName?.substringAfter(":id/") ?: ""
            if (ADDRESS_BAR_IDS.any { id.contains(it) } && node.text != null) return node
            for (i in 0 until node.childCount) node.getChild(i)?.let { queue.addLast(it) }
        }
        return null
    }

    /**
     * A page opened with "Preview page" from a link's menu, in a sheet over
     * the tab: its header's origin line and Close button. Chromium's
     * ids, which Brave keeps; null when no preview is showing. The sheet is
     * looked in, since the header's own frame isn't reported to services,
     * and while the sheet is open neither is the tab's address bar.
     */
    private fun preview(root: AccessibilityNodeInfo, pkg: String): Pair<AccessibilityNodeInfo, AccessibilityNodeInfo?>? {
        val sheet = root.findAccessibilityNodeInfosByViewId("$pkg:id/bottom_sheet")
            .firstOrNull { it.isVisibleToUser } ?: return null
        val origin = sheet.findAccessibilityNodeInfosByViewId("$pkg:id/origin").firstOrNull() ?: return null
        return origin to sheet.findAccessibilityNodeInfosByViewId("$pkg:id/close").firstOrNull()
    }

    private fun log(pkg: String, host: String?, own: String? = host) {
        underneath[pkg] = own?.takeIf { it != host }
        if (pkg in shown && shown[pkg] == host) return
        shown[pkg] = host
        Store.addSiteMark(this, pkg, System.currentTimeMillis(), host)
    }

    /** Closes every browser's site span, for when this service starts or stops. */
    private fun endSites() {
        val now = System.currentTimeMillis()
        for (pkg in Sites.BROWSERS) {
            Store.addSiteMark(this, pkg, now, null)
            shown[pkg] = null
            underneath[pkg] = null
        }
    }

    override fun onInterrupt() {}

    companion object {
        /** How long window changes must stop before the windows are looked at. */
        private const val SCAN_DELAY_MS = 120L
        /** Window changes nothing on screen shows: a new title, or where accessibility focus is. */
        private const val UNSEEN_CHANGES = AccessibilityEvent.WINDOWS_CHANGE_TITLE or AccessibilityEvent.WINDOWS_CHANGE_ACCESSIBILITY_FOCUSED
        /** How long the default launcher package is cached before re-querying PackageManager. */
        private const val HOME_CACHE_MS = 60_000L

        /** Parts of the view ids Chromium forks give their address bar. */
        private val ADDRESS_BAR_IDS = listOf("url_bar", "location_bar", "omnibox")

        /**
         * Events that only a person causes: a tap, a long press, a scroll, or
         * typing. Window and content changes don't count, since apps make
         * those by themselves (a timer ticking, a dialog opening).
         */
        private val INPUTS = setOf(
            AccessibilityEvent.TYPE_VIEW_CLICKED, AccessibilityEvent.TYPE_VIEW_LONG_CLICKED,
            AccessibilityEvent.TYPE_VIEW_SCROLLED, AccessibilityEvent.TYPE_VIEW_TEXT_CHANGED,
        )

        @Volatile private var instance: VoucherAccessibilityService? = null

        /** What is blocked changed (the Enforcer calls this): look at the app in front again. */
        fun recheck() {
            val service = instance ?: return
            service.main.post { if (instance === service) service.checkFront() }
        }
    }
}
