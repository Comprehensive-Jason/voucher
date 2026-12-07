package io.github.comprehensivejason.voucher.wear

import android.content.Context
import android.util.Base64
import io.github.comprehensivejason.voucher.watch.Glance
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Debug builds only: a test Ledger standing in for the phone, for a watch
 * emulator with no phone paired (DebugFeed sets it up). It makes the Glance
 * the way the phone does (Glance.of) and tears and answers "Why now?" the way
 * the phone would, but reads the Unlock's end without checking its signature.
 * Release builds have no such fallback (src/release).
 */
object Fallback {
    private const val PREFS = "debug-ledger"

    fun remember(ctx: Context, url: String, code: String?) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("url", url).putString("code", code).apply()
    }

    fun standsIn(ctx: Context): Boolean = url(ctx) != null

    private fun url(ctx: Context) = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("url", null)
    private fun code(ctx: Context) = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("code", null)

    private fun call(ctx: Context, path: String, body: JSONObject? = null): Pair<Int, String> {
        val conn = URL(url(ctx) + path).openConnection() as HttpURLConnection
        code(ctx)?.let { conn.setRequestProperty("Authorization", "Bearer $it") }
        if (body != null) {
            conn.requestMethod = "POST"
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")
            conn.outputStream.use { it.write(body.toString().toByteArray()) }
        } else if (path.startsWith("/redeem")) {
            conn.requestMethod = "POST"
        }
        val status = conn.responseCode
        val text = runCatching { (if (status < 400) conn.inputStream else conn.errorStream).bufferedReader().readText() }.getOrDefault("")
        conn.disconnect()
        return status to text
    }

    /** Reads the test Ledger and keeps a Glance from it. Blocking. */
    fun refresh(ctx: Context) {
        val status = JSONObject(call(ctx, "/status").second)
        val glance = Glance.of(status, endsAt(status), status.optBoolean("curfew_active"), released = false, now = System.currentTimeMillis() / 1000)
        Glances.keep(ctx, glance.toJson().toString())
    }

    /** When the running Unlock ends, from its wire's payload (`<payload>.<signature>`), unchecked. */
    private fun endsAt(status: JSONObject): Long? {
        val wire = status.optJSONObject("unlock")?.optString("wire")?.takeIf { it.isNotEmpty() } ?: return null
        return runCatching {
            val payload = Base64.decode(wire.substringBefore('.'), Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP)
            JSONObject(String(payload)).getLong("ends_at")
        }.getOrNull()?.takeIf { it > System.currentTimeMillis() / 1000 }
    }

    /** Answers what the watch asks the phone. Blocking. */
    fun ask(ctx: Context, path: String, data: ByteArray): String? = runCatching {
        when (path) {
            Glance.TEAR -> {
                val ok = call(ctx, "/redeem?count=1").first == 200
                refresh(ctx)
                if (ok) Glance.TORN else "no"
            }
            Glance.REASON -> if (call(ctx, "/reason", JSONObject().put("reason", String(data).lowercase())).first == 200) "ok" else "no"
            else -> null
        }
    }.getOrNull()
}
