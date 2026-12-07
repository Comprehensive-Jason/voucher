package io.github.comprehensivejason.voucher.wear

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.wear.compose.material3.AppScaffold
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.navigation.SwipeDismissableNavHost
import androidx.wear.compose.navigation.composable
import androidx.wear.compose.navigation.rememberSwipeDismissableNavController
import io.github.comprehensivejason.voucher.watch.Glance
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val HOME = "home"
private const val TORN = "torn"
private const val FAILED = "failed"

/** The app: the slip, Today below it, and what follows a tear. Swiping right goes back. */
@Composable
fun WatchApp() {
    val ctx = LocalContext.current
    val glance by remember { Glances.flow(ctx) }.collectAsState(Glances.last(ctx))
    val inReach by remember { Phone.reachable(ctx) }.collectAsState(true)
    val now by produceState(System.currentTimeMillis() / 1000) {
        while (true) { value = System.currentTimeMillis() / 1000; delay(1000) }
    }
    val nav = rememberSwipeDismissableNavController()
    val scope = rememberCoroutineScope()
    var tearing by remember { mutableStateOf(false) }
    /** Whether the phone answered the last tear that didn't go through. */
    var answered by remember { mutableStateOf(true) }
    /** After a tear the phone didn't answer, the Glance from before it. The
     *  phone sends only changes, and a tear that landed changes the Bank or
     *  the Unlock, so tearing here waits until a Glance with a different one
     *  arrives: time passing doesn't prove it didn't land, and nor does a
     *  change to the rest (steps counting while the tear waits its turn on
     *  the phone). Tearing on the phone still works, and its change releases
     *  this; so does reopening the watch app. */
    var unsureOf by remember { mutableStateOf<Glance?>(null) }
    fun checking(): Boolean {
        val unsure = unsureOf ?: return false
        val g = glance ?: return true
        return g.bank == unsure.bank && g.unlockEndsAt == unsure.unlockEndsAt
    }

    fun go(route: String) {
        if (nav.currentDestination?.route == HOME) nav.navigate(route)
    }
    fun tear() {
        if (tearing || checking()) return
        tearing = true
        // The Glance from before the tear: one arriving while the phone is
        // slow to answer is already the tear's.
        val before = glance
        scope.launch {
            val answer = Phone.ask(ctx, Glance.TEAR)
            tearing = false
            // Never sent, it certainly didn't land, so it can be tried again.
            answered = answer != null
            if (answer == null) unsureOf = before
            go(if (answer == Glance.TORN) TORN else FAILED)
        }
    }

    MaterialTheme {
        AppScaffold {
            SwipeDismissableNavHost(navController = nav, startDestination = HOME) {
                composable(HOME) {
                    val g = glance
                    if (g == null) ScreenScaffold { Waiting() }
                    else Pages(
                        slip = { toToday ->
                            ScreenScaffold {
                                Home(g, now, inReach, Glances.lastSeen(ctx), tearing, onTear = ::tear, onToday = toToday, checking = checking())
                            }
                        },
                        today = { list -> Today(g, list) },
                    )
                }
                composable(TORN) {
                    ScreenScaffold(timeText = {}) {
                        glance?.let { g ->
                            Torn(g) { reason ->
                                scope.launch { Phone.ask(ctx, Glance.REASON, reason.toByteArray()) }
                                nav.popBackStack()
                            }
                        }
                    }
                }
                composable(FAILED) {
                    ScreenScaffold {
                        Failed(glance, answered) {
                            nav.popBackStack()
                            // Unanswered, the tear may have landed: the slip looks at the phone's latest Glance instead.
                            if (answered) tear()
                        }
                    }
                    // However the screen is left (the button or a swipe), an unanswered tear re-reads the Bank.
                    DisposableEffect(Unit) { onDispose { if (!answered) Glances.fetch(ctx) } }
                }
            }
        }
    }
    LaunchedEffect(Unit) { if (glance == null) Glances.fetch(ctx) }
}
