// Where the points of a line chart over time go, and what is written beside it. No UI code.
package tw.idv.woofdog.easyhealthrecord.health

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow

/** More points than this would hide the line. */
const val MAX_DOTS = 60
private const val DAY = 1440L

/** A point with the minutes since some fixed time and its value. */
data class Place(val minutes: Long, val value: Double)

/** The range of the values, and what is written beside it. */
class Scale
private constructor(
    val first: Long,
    val last: Long,
    val low: Double,
    val high: Double,
    val marks: List<Double>,
) {
    /** The place between the left and the right edge, from 0 to 1. */
    fun across(minutes: Long): Float =
        if (last == first) 0.5f else ((minutes - first).toDouble() / (last - first)).toFloat()

    /** The place between the top and the bottom, from 0 to 1. */
    fun down(value: Double): Float = ((high - value) / (high - low)).toFloat()

    /** Dates at equal distances, with their place from 0 to 1. */
    fun dates(): List<Pair<Float, String>> {
        val long = last - first > 300 * DAY
        val dates = ArrayList<Pair<Float, String>>()
        for (i in 0..3) {
            val minutes = first + (last - first) * i / 3
            val date = Date.fromMinutes(minutes) ?: continue
            val label = if (long) "${date.year}/${date.month}" else "${date.month}/${date.day}"
            if (dates.lastOrNull()?.second != label) dates.add(across(minutes) to label)
        }
        return dates
    }

    /** The point whose time is the closest to [across], a place from 0 to 1. */
    fun nearest(places: List<Place>, across: Float): Int? =
        places.indices.minByOrNull { abs(across(places[it].minutes) - across) }

    companion object {
        /** `null` without any point. */
        fun of(places: List<Place>): Scale? {
            if (places.isEmpty()) return null
            val first = places.minOf { it.minutes }
            val last = places.maxOf { it.minutes }
            var low = places.minOf { it.value }
            var high = places.maxOf { it.value }
            val margin = if (high > low) (high - low) * 0.12 else 1.0
            low -= margin
            high += margin
            val step = step((high - low) / 5)
            val marks = (ceil(low / step).toLong()..floor(high / step).toLong()).map { it * step }
            return Scale(first, last, low, high, marks)
        }
    }
}

/** The next larger number that is 1, 2 or 5 followed by zeros. */
fun step(least: Double): Double {
    val power = 10.0.pow(floor(log10(least)))
    val round = listOf(1.0, 2.0, 5.0, 10.0).map { it * power }
    return round.firstOrNull { it >= least * (1 - 1e-9) } ?: round[3]
}
