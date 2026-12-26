// The records of a page and how they are arranged into rows. No UI code.
package tw.idv.woofdog.easyhealthrecord.health

import java.math.BigDecimal

/** One row of a list: the header of a month, or a record. */
sealed interface Row {
    data class MonthRow(val month: Month) : Row

    data class Item(val record: Record) : Row
}

/**
 * The records of a page and the display range. It never changes: the changes return a new one, so
 * that the screen sees them.
 */
class Content private constructor(val all: List<Record>, val range: ClosedRange<Date>?) {
    val shown: List<Record>
    val months: List<Month>
    /** The row of the header of each month. */
    private val headers: IntArray
    /** How many decimals each value is shown with. */
    private val decimals: IntArray

    init {
        val position = range?.let { position(all, it) } ?: all.indices
        shown =
            if (position.isEmpty()) emptyList() else all.subList(position.first, position.last + 1)
        val width = shown.maxOfOrNull { it.entry.values.size } ?: 0
        decimals =
            IntArray(width) { i ->
                Numbers.decimals(shown.mapNotNull { it.entry.values.getOrNull(i) })
            }
        months = months(shown)
        headers = IntArray(months.size) { months[it].range.first + it }
    }

    val rowCount: Int
        get() = shown.size + months.size

    /** A value the way its column shows it. What has not been measured is empty. */
    fun text(field: Int, value: BigDecimal): String =
        if (value.signum() == 0) "" else Numbers.fixed(value, decimals.getOrElse(field) { 0 })

    fun withRange(range: ClosedRange<Date>?): Content = Content(all, range)

    fun insert(r: Record): Content {
        val list = ArrayList<Record>(all.size + 1)
        list.addAll(all)
        list.add(partitionPoint(all) { before(it, r) }, r)
        return Content(list, range)
    }

    fun replace(r: Record): Content = Content(all.filter { it.id != r.id }, range).insert(r)

    fun remove(id: Long): Content = Content(all.filter { it.id != id }, range)

    fun row(row: Int): Row? {
        if (row < 0) return null
        val month = monthOf(row)
        if (month >= headers.size) return null
        if (headers[month] == row) return Row.MonthRow(months[month])
        return shown.getOrNull(row - month - 1)?.let { Row.Item(it) }
    }

    /** The month that a row belongs to. */
    fun monthOf(row: Int): Int = maxOf(0, partitionPoint(headers.asList()) { it <= row } - 1)

    fun rowOfMonth(month: Int): Int = headers.getOrElse(month) { 0 }

    fun rowOf(id: Long): Int? {
        val i = shown.indexOfFirst { it.id == id }
        if (i < 0) return null
        return i + partitionPoint(months) { it.range.first <= i }
    }

    fun get(id: Long): Record? = shown.firstOrNull { it.id == id }

    companion object {
        /** The records must be sorted by time and number. */
        fun of(all: List<Record>): Content = Content(all, null)

        private fun before(a: Record, b: Record): Boolean =
            a.entry.time < b.entry.time || (a.entry.time == b.entry.time && a.id < b.id)
    }
}

/** The number of leading items for which [before] holds. */
private fun <T> partitionPoint(list: List<T>, before: (T) -> Boolean): Int {
    var (low, high) = 0 to list.size
    while (low < high) {
        val mid = (low + high) ushr 1
        if (before(list[mid])) low = mid + 1 else high = mid
    }
    return low
}
