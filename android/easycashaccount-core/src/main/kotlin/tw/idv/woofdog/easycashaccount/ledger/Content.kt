// The transactions of a page and how they are arranged into rows. No UI code.
package tw.idv.woofdog.easycashaccount.ledger

/** One row of a list: the header of a month, or a transaction. */
sealed interface Row {
    data class MonthRow(val month: Month) : Row

    data class Item(val transaction: Transaction) : Row
}

/**
 * The transactions of a page and the display range. It never changes: the changes return a new one,
 * so that the screen sees them.
 */
class Content private constructor(val all: List<Transaction>, val range: ClosedRange<Date>?) {
    private val start: Int
    val shown: List<Transaction>
    val months: List<Month>
    /** The row of the header of each month. */
    private val headers: IntArray
    val sums: Sums

    init {
        val position = range?.let { position(all, it) } ?: all.indices
        start = position.first
        shown = if (position.isEmpty()) emptyList() else all.subList(start, position.last + 1)
        months = months(shown)
        headers = IntArray(months.size) { months[it].range.first + it }
        sums = Sums.of(shown)
    }

    val rowCount: Int
        get() = shown.size + months.size

    fun withRange(range: ClosedRange<Date>?): Content = Content(all, range)

    fun insert(t: Transaction): Content {
        val list = ArrayList<Transaction>(all.size + 1)
        list.addAll(all)
        val i = partitionPoint(all) { before(it, t) }
        list.add(i, t)
        return Content(list, range)
    }

    fun replace(t: Transaction): Content = Content(all.filter { it.no != t.no }, range).insert(t)

    fun remove(no: Long): Content = Content(all.filter { it.no != no }, range)

    fun renameType(from: String, to: String): Content =
        Content(
            all.map {
                if (it.entry.typeName == from) it.copy(entry = it.entry.copy(typeName = to)) else it
            },
            range,
        )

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

    fun rowOf(no: Long): Int? {
        val i = shown.indexOfFirst { it.no == no }
        if (i < 0) return null
        return i + partitionPoint(months) { it.range.first <= i }
    }

    fun get(no: Long): Transaction? = shown.firstOrNull { it.no == no }

    /** The transaction after or before [no] that takes its place when it is deleted. */
    fun neighbor(no: Long, down: Boolean): Long? {
        val i = shown.indexOfFirst { it.no == no }
        if (i < 0) return null
        return shown.getOrNull(if (down) i + 1 else i - 1)?.no
    }

    companion object {
        /** The transactions must be sorted by date and number. */
        fun of(all: List<Transaction>): Content = Content(all, null)

        private fun before(a: Transaction, b: Transaction): Boolean =
            a.entry.date < b.entry.date || (a.entry.date == b.entry.date && a.no < b.no)
    }
}
