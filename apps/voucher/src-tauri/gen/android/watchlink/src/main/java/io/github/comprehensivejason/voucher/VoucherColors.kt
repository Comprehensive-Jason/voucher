package io.github.comprehensivejason.voucher

/**
 * The app's color tokens for the parts that don't read CSS: the widget, the
 * live wallpaper, the notifications, and the watch. Each mirrors a token in
 * packages/core/src/theme.css (named in its comment), and the swatch defaults and
 * LEGACY mirror packages/core/src/palette.ts, so change them together.
 */
object VoucherColors {
    // Neutrals
    const val GROUND = 0xFF0E0F11.toInt()        // --ground
    const val SURFACE = 0xFF16181B.toInt()       // --surface
    const val RAISED = 0xFF1F2226.toInt()        // --raised
    const val LINE = 0xFF2A2E33.toInt()          // --line
    const val LINE_STRONG = 0xFF3A3F45.toInt()   // --line-strong
    const val FAINT = 0xFF7B8187.toInt()         // --faint
    const val MUTED = 0xFFA3A8AD.toInt()         // --muted
    const val INK_SOFT = 0xFFC9CDD1.toInt()      // --ink-soft
    const val INK = 0xFFF2F2F0.toInt()           // --ink

    // Voucher green and gold
    const val VOUCHER = 0xFF3DDC84.toInt()       // --voucher
    const val VOUCHER_ON = 0xFF07170D.toInt()    // --voucher-on
    const val SOURCE_ON = 0xFF000000.toInt()     // --source-on: a count on a source's swatch
    const val VOUCHER_DEEP = 0xFF35975F.toInt()  // --voucher-deep, resolved: one down the stack
    const val VOUCHER_DEEPER = 0xFF295C3E.toInt() // --voucher-deeper, resolved: two down
    const val VOUCHER_WASH = 0xFF192821.toInt()  // --voucher-wash, resolved
    const val GOAL = 0xFFFFB547.toInt()          // --goal
    const val GOAL_DEEP = 0xFFAE7E3B.toInt()     // a full Bank's stack, shaded as the green one is
    const val GOAL_DEEPER = 0xFF684E2C.toInt()
    const val GOAL_TRACK = 0xFF4A3A24.toInt()    // gold at 25% on --surface: the goal still to earn
    const val SPEND = 0xFFFFA09C.toInt()         // --spend
    const val WORSE_TEXT = 0xFFE7556F.toInt()    // --worse-text

    // Curfew (night)
    const val NIGHT = 0xFF7D8CFF.toInt()         // --night
    const val NIGHT_BG = 0xFF151935.toInt()      // --night-bg
    const val NIGHT_STACK_1 = 0xFF242E63.toInt() // --night-stack-1
    const val NIGHT_STACK_2 = 0xFF1B2350.toInt() // --night-stack-2
    const val NIGHT_VOUCHER = 0xFF2E3A78.toInt() // --night-voucher
    const val NIGHT_MUTED = 0xFFB8BDE6.toInt()   // --night-muted
    const val NIGHT_INK = 0xFFC9CFFF.toInt()     // --night-ink
    const val NIGHT_RAISED = 0xFF1F2440.toInt()  // --night-raised
    const val NIGHT_BRIGHT = 0xFFE8EBFF.toInt()  // --night-bright

    /** Default colors for the sources Voucher ships with, and for the ones from
     *  before groups that a Ledger may still hold (sources.ts SOURCES). */
    val SOURCE_DEFAULTS: Map<String, Int> = mapOf(
        "tasks" to 0xFF289FFB.toInt(),      // Blue
        "obsidian" to 0xFFB57AE2.toInt(),   // Violet
        "workout" to 0xFFE2781F.toInt(),    // Orange
        "reading" to 0xFFC1D58A.toInt(),    // Light olive
        "readwise" to 0xFFC1D58A.toInt(),   // Light olive
        "moonreader" to 0xFF8BA60C.toInt(), // Olive
        "anki" to 0xFFF4B3EC.toInt(),       // Light purple
        "steps" to 0xFF05AFA5.toInt(),      // Teal
        "plans" to 0xFF0CA8D1.toInt(),      // Cyan
    )

    /** Colors for groups the person makes, taken by the id's hash (sources.ts SPARE). */
    val SPARE: List<Int> = listOf(
        0xFF7DD9FB.toInt(), // Light cyan
        0xFFC1D58A.toInt(), // Light olive
        0xFFF4B3EC.toInt(), // Light purple
        0xFFF698FE.toInt(), // Light orchid
        0xFFACD6FF.toInt(), // Light blue
        0xFF76E0D6.toInt(), // Light teal
        0xFFE3CBB1.toInt(), // Pale orange
    )

    /** The color a source is drawn in before any choice on Rules, as the
     *  app's defaultColorOf picks it: the shipped default, or a spare by the
     *  sum of the id's characters. JavaScript's [...id] with charCodeAt(0)
     *  counts only the first half of a surrogate pair, so this skips the second. */
    fun defaultOf(id: String): Int =
        SOURCE_DEFAULTS[id] ?: SPARE[id.sumOf { if (it.isLowSurrogate()) 0 else it.code } % SPARE.size]

    /** Old colors a Ledger may still hold, and the swatch each became (palette.ts LEGACY). */
    private val LEGACY: Map<String, String> = mapOf(
        "#aeccfe" to "#acd6ff", "#9890d0" to "#f698fe",
        "#05736c" to "#088988", "#086e8a" to "#1284a0", "#015189" to "#3c7cb5", "#7a5589" to "#8169a9", "#8e4381" to "#9b6090",
        "#874c69" to "#966973", "#984b00" to "#a5663a", "#5a6c04" to "#737f34", "#616467" to "#75787b",
        "#e5609b" to "#e6688d", "#5bc8ff" to "#7dd9fb", "#9be36d" to "#c1d58a", "#c3a6ff" to "#b57ae2",
        "#7d8cff" to "#d26ec1",
    )

    /** A source's colour: the one chosen on Rules (a swatch that moved in a
     *  retheme shows as the one it became), or the app's default for it. The
     *  Ledger sends each source's name, and its colour once one is chosen. */
    fun source(s: org.json.JSONObject): Int =
        parse(s.optString("color")) ?: defaultOf(s.optString("id"))

    /** [share] of [color] over [ground], as an opaque color. */
    fun over(color: Int, share: Float, ground: Int): Int {
        fun part(shift: Int) = Math.round(((color shr shift) and 0xFF) * share + ((ground shr shift) and 0xFF) * (1 - share)) shl shift
        return (0xFF shl 24) or part(16) or part(8) or part(0)
    }

    /** A saved "#rrggbb" as an opaque color, through LEGACY; null when it isn't one. */
    fun parse(hex: String): Int? {
        if (hex.length != 7 || !hex.startsWith("#")) return null
        val now = LEGACY[hex.lowercase()] ?: hex
        return now.substring(1).toLongOrNull(16)?.let { (0xFF000000 or it).toInt() }
    }
}
