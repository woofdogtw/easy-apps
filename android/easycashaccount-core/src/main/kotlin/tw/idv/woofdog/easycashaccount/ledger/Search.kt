// Search. All transactions are in memory, so it compares the list directly; results can be
// searched again.
package tw.idv.woofdog.easycashaccount.ledger

import java.math.BigDecimal

/** Conditions that are not set are `null`. */
data class Conditions(
    /** One matching condition is enough; otherwise all must match. */
    val any: Boolean = false,
    val date: ClosedRange<Date>? = null,
    val typeName: String? = null,
    val kind: Kind? = null,
    val money: ClosedRange<BigDecimal>? = null,
    val descript: String? = null,
    val location: String? = null,
)

/**
 * Texts match partially and ignore case. Without any condition the result is empty, like the
 * original.
 */
fun search(transactions: List<Transaction>, conditions: Conditions): List<Transaction> {
    val typeName = conditions.typeName?.lowercase()
    val descript = conditions.descript?.lowercase()
    val location = conditions.location?.lowercase()
    fun contains(text: String, part: String?) = part?.let { text.lowercase().contains(it) }
    return transactions.filter { t ->
        val e = t.entry
        val checks =
            listOfNotNull(
                conditions.date?.let { e.date in it },
                conditions.kind?.let { it == e.kind },
                conditions.money?.let { e.money in it },
                contains(e.typeName, typeName),
                contains(e.descript, descript),
                contains(e.location, location),
            )
        checks.isNotEmpty() && if (conditions.any) checks.any { it } else checks.all { it }
    }
}

/** The position of the display range in the list. The list must be sorted by date. */
fun position(transactions: List<Transaction>, range: ClosedRange<Date>): IntRange {
    val start = partitionPoint(transactions) { it.entry.date < range.start }
    val end = partitionPoint(transactions) { it.entry.date <= range.endInclusive }
    return start until maxOf(start, end)
}

/** The index of the first element for which [before] is false; [before] must be monotonic. */
internal fun <T> partitionPoint(list: List<T>, before: (T) -> Boolean): Int {
    var low = 0
    var high = list.size
    while (low < high) {
        val mid = (low + high) ushr 1
        if (before(list[mid])) low = mid + 1 else high = mid
    }
    return low
}
