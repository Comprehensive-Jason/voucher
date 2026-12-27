package io.github.comprehensivejason.voucher.wear

import android.os.SystemClock
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.wear.compose.material3.AppScaffold
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.ProvideTextStyle
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.navigation.SwipeDismissableNavHost
import androidx.wear.compose.navigation.composable
import androidx.wear.compose.navigation.rememberSwipeDismissableNavController
import io.github.comprehensivejason.voucher.watch.Glance
import java.util.UUID
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

private const val HOME = "home"
/** How long an unanswered tear is asked about again rather than torn anew:
 *  long past any wait on the phone, short of a deliberate second tear. */
private const val PENDING_MS = 2 * 60_000L
/** How long a tear waits for the Glance after it. */
private const val KEPT_MS = 1500L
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
    /** When the Unlock ended before the last tear. Until the phone sends one
     *  that ends later, its kept reason is from an earlier tear. */
    var endedAt by rememberSaveable { mutableStateOf<Long?>(null) }
    /** A tear the phone didn't answer, and when it was first asked. It may
     *  still land (waiting its turn on the phone), so Try again, and the
     *  next drag for a while, ask about it again by its id, and the phone
     *  answers for that one instead of tearing another. Kept if the activity
     *  is recreated (the elapsed-time clock runs on across that). */
    var pending by rememberSaveable { mutableStateOf<Pair<String, Long>?>(null) }

    /** The minutes the last tear added, as the slip said when it was torn. */
    var added by rememberSaveable { mutableStateOf(0) }

    fun go(route: String) {
        if (nav.currentDestination?.route == HOME) nav.navigate(route)
    }
    /** `retry`: Try again on the failed screen, which always asks about the
     *  tear it failed on; a drag from the slip does only within PENDING_MS. */
    fun tear(retry: Boolean = false) {
        if (tearing) return
        tearing = true
        val now = SystemClock.elapsedRealtime()
        val unanswered = pending?.takeIf { retry || now - it.second < PENDING_MS }
        val id = unanswered?.first ?: UUID.randomUUID().toString()
        if (unanswered == null) {
            added = glance?.tearMinutes(System.currentTimeMillis() / 1000) ?: 0
            endedAt = glance?.unlockEndsAt
        }
        scope.launch {
            val answer = Phone.ask(ctx, Glance.TEAR, id.toByteArray())
            // The phone sends the kept reason just after its answer: a short wait, so the question opens with it.
            if (answer == Glance.TORN) withTimeoutOrNull(KEPT_MS) { snapshotFlow { glance?.unlockEndsAt }.first { it != null && it != endedAt } }
            tearing = false
            // Never sent (no phone in reach), a new tear didn't land; one asked
            // about again still may have, the first time it was sent.
            val unknown = answer == null || (answer == Phone.UNSENT && unanswered != null)
            pending = if (unknown) id to (unanswered?.second ?: now) else null
            go(if (answer == Glance.TORN) TORN else FAILED)
        }
    }

    MaterialTheme {
        ProvideTextStyle(TextStyle(fontFamily = Face.text)) { AppScaffold {
            SwipeDismissableNavHost(navController = nav, startDestination = HOME) {
                composable(HOME) {
                    val g = glance
                    if (g == null) ScreenScaffold { Waiting() }
                    else Pages(
                        slip = { toToday ->
                            ScreenScaffold {
                                Home(g, now, inReach, Glances.lastSeen(ctx), tearing, onTear = ::tear, onToday = toToday)
                            }
                        },
                        today = { list -> Today(g, list) },
                    )
                }
                composable(TORN) {
                    val keeps = glance?.takeIf { it.unlockEndsAt != endedAt }?.keptReason
                    Torn(added, keeps) { reason ->
                        scope.launch { Phone.ask(ctx, Glance.REASON, reason.toByteArray()) }
                        nav.popBackStack()
                    }
                }
                composable(FAILED) {
                    ScreenScaffold {
                        Failed(glance, answered = pending == null) {
                            nav.popBackStack()
                            tear(retry = true)
                        }
                    }
                }
            }
        } }
    }
}
