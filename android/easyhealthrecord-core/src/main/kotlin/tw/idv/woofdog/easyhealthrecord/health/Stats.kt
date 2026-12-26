// Grouping by month, the display range, and the calculations of the statistics page.
package tw.idv.woofdog.easyhealthrecord.health

import java.math.BigDecimal
import java.math.RoundingMode

/** One month of a list. */
data class Month(
    /** `YYYYMM` */
    val yearMonth: Int,
    /** Position in the list. */
    val range: IntRange,
)

/** Groups by month. The list must be sorted by time. */
fun months(records: List<Record>): List<Month> {
    val months = ArrayList<Month>()
    var start = 0
    for (i in 1..records.size) {
        val month = records[start].entry.time.date.yearMonth
        if (i == records.size || records[i].entry.time.date.yearMonth != month) {
            months.add(Month(month, start until i))
            start = i
        }
    }
    return months
}

/**
 * The position of the display range in the list, with all of its last day. The list must be sorted
 * by time.
 */
fun position(records: List<Record>, range: ClosedRange<Date>): IntRange {
    val start = partition(records) { it.entry.time.date < range.start }
    val end = partition(records) { it.entry.time.date <= range.endInclusive }
    return start until maxOf(start, end)
}

/** The first index where [before] is false, for a list where it is true up to some point. */
private fun partition(records: List<Record>, before: (Record) -> Boolean): Int {
    var (low, high) = 0 to records.size
    while (low < high) {
        val middle = (low + high) / 2
        if (before(records[middle])) low = middle + 1 else high = middle
    }
    return low
}

/** What a row of the statistics is about. */
sealed interface Subject {
    data class OfField(val field: Field) : Subject

    /** Glucose values at different times of the day cannot be compared. */
    data class OfMeal(val meal: Meal) : Subject
}

data class Summary(
    val subject: Subject,
    /** Everything that has been measured, from old to new. Never empty. */
    val points: List<Pair<Moment, BigDecimal>>,
    val min: BigDecimal,
    val latest: BigDecimal,
    val max: BigDecimal,
    /** Always two decimals. */
    val average: BigDecimal,
)

/** One summary for everything that has been measured. The list must be sorted by time. */
fun summaries(kind: Kind, records: List<Record>): List<Summary> {
    fun points(value: (Record) -> BigDecimal?) = records.mapNotNull { r ->
        value(r)?.takeIf { it.signum() != 0 }?.let { r.entry.time to it }
    }
    return if (kind == Kind.GLUCOSE) {
        Meal.entries.mapNotNull { meal ->
            val value = { r: Record ->
                r.entry.values.firstOrNull()?.takeIf { r.entry.meal == meal }
            }
            summary(Subject.OfMeal(meal), points(value))
        }
    } else {
        kind.fields.mapIndexedNotNull { i, field ->
            summary(Subject.OfField(field), points { it.entry.values.getOrNull(i) })
        }
    }
}

private fun summary(subject: Subject, points: List<Pair<Moment, BigDecimal>>): Summary? {
    if (points.isEmpty()) return null
    val values = points.map { it.second }
    val sum = values.fold(BigDecimal.ZERO, BigDecimal::add)
    val average = sum.divide(BigDecimal(values.size), 2, RoundingMode.HALF_UP)
    return Summary(
        subject,
        points,
        values.minWithOrNull(BigDecimal::compareTo)!!,
        values.last(),
        values.maxWithOrNull(BigDecimal::compareTo)!!,
        average,
    )
}

/** The latest value of each field, for comparison when the next one is entered. */
fun latest(kind: Kind, records: List<Record>): List<BigDecimal?> =
    kind.fields.indices.map { i ->
        records.asReversed().firstNotNullOfOrNull { r ->
            r.entry.values.getOrNull(i)?.takeIf { it.signum() != 0 }
        }
    }
