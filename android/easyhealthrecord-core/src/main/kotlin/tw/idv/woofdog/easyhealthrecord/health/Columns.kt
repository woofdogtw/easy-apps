// How the values of a record are placed: in a table if every column has enough room, otherwise
// below each other. No UI code; the widths are in dp.
package tw.idv.woofdog.easyhealthrecord.health

import kotlin.math.floor

/** The space at the sides. */
private const val MARGIN = 16f
/** The most that a column of numbers gets. The comments take the rest. */
private const val WIDEST = 80f
/** Names of four Chinese characters need this to fit into one line. */
private const val ONE_LINE = 72f
private const val WIDEST_CELL = 110f

/** The least width of each column. */
private class Minimum(
    val time: Float,
    val values: List<Float>,
    val meal: Float?,
    val comment: Float,
)

private fun minimum(kind: Kind): Minimum =
    when (kind) {
        Kind.WEIGHT ->
            Minimum(134f, listOf(50f, 46f, 46f, 46f, 50f, 44f, 50f, 46f, 46f, 44f), null, 120f)
        Kind.PRESSURE -> Minimum(134f, listOf(64f, 64f, 56f), null, 140f)
        Kind.GLUCOSE -> Minimum(134f, listOf(72f), 78f, 140f)
    }

/** The widths of a table. */
data class Columns(
    val time: Float,
    val values: List<Float>,
    val meal: Float?,
    val comment: Float,
    /** The names need two lines. */
    val twoLines: Boolean,
) {
    companion object {
        /** `null` when the table does not fit. */
        fun table(kind: Kind, room: Float): Columns? {
            val least = minimum(kind)
            val meal = least.meal ?: 0f
            val needed = least.time + least.values.sum() + meal + least.comment + MARGIN
            if (room < needed) return null
            val more = floor((room - needed) / 2f / least.values.size)
            val values = least.values.map { (it + more).coerceAtMost(WIDEST).coerceAtLeast(it) }
            val rest = room - MARGIN - least.time - meal - values.sum()
            return Columns(least.time, values, least.meal, rest, values.any { it < ONE_LINE })
        }

        /** How many values are in a line when the table does not fit. */
        fun perLine(kind: Kind): Int =
            when (kind) {
                Kind.WEIGHT -> 5
                Kind.PRESSURE -> 3
                Kind.GLUCOSE -> 2
            }

        /** The width of a value when the table does not fit. */
        fun cell(kind: Kind, room: Float): Float =
            floor(room / perLine(kind)).coerceAtMost(WIDEST_CELL)
    }
}
