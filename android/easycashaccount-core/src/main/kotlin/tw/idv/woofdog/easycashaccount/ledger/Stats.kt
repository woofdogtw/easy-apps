// Sums, grouping by month, and the calculations of the statistics pages.
package tw.idv.woofdog.easycashaccount.ledger

import java.math.BigDecimal
import java.math.MathContext
import java.math.RoundingMode
import java.time.temporal.ChronoUnit

data class Sums(
    val income: BigDecimal = BigDecimal.ZERO,
    val expense: BigDecimal = BigDecimal.ZERO,
    val budget: BigDecimal = BigDecimal.ZERO,
) {
    operator fun get(kind: Kind): BigDecimal =
        when (kind) {
            Kind.INCOME -> income
            Kind.EXPENSE -> expense
            Kind.BUDGET -> budget
        }

    operator fun plus(t: Transaction): Sums =
        when (t.entry.kind) {
            Kind.INCOME -> copy(income = income + t.entry.money)
            Kind.EXPENSE -> copy(expense = expense + t.entry.money)
            Kind.BUDGET -> copy(budget = budget + t.entry.money)
        }

    /** The grand total, called "remain" on the budget page: income + budget - expense. */
    val remain: BigDecimal
        get() = income + budget - expense

    companion object {
        fun of(transactions: List<Transaction>): Sums = transactions.fold(Sums()) { s, t -> s + t }
    }
}

/** One month of a list. */
data class Month(
    /** `YYYYMM` */
    val yearMonth: Int,
    /** Position in the list. */
    val range: IntRange,
    val sums: Sums,
)

/** Groups by month. The list must be sorted by date. */
fun months(transactions: List<Transaction>): List<Month> {
    val out = ArrayList<Month>()
    var start = 0
    while (start < transactions.size) {
        val ym = transactions[start].entry.date.yearMonth
        var end = start
        var sums = Sums()
        while (end < transactions.size && transactions[end].entry.date.yearMonth == ym) {
            sums += transactions[end]
            end++
        }
        out.add(Month(ym, start until end, sums))
        start = end
    }
    return out
}

/** Sums per type, in order of appearance. */
fun byType(transactions: List<Transaction>): List<Pair<String, Sums>> {
    val map = LinkedHashMap<String, Sums>()
    for (t in transactions) map[t.entry.typeName] = (map[t.entry.typeName] ?: Sums()) + t
    return map.toList()
}

/**
 * Average per day = remain / (end - today + 1), rounded to three decimals. `null` when the end date
 * is before today.
 */
fun dailyRemain(remain: BigDecimal, today: Date, end: Date): BigDecimal? {
    val from = today.toLocalDate() ?: return null
    val to = end.toLocalDate() ?: return null
    val days = ChronoUnit.DAYS.between(from, to) + 1
    if (days <= 0) return null
    return remain
        .divide(BigDecimal.valueOf(days), Money.MAX_DECIMALS, RoundingMode.HALF_UP)
        .stripTrailingZeros()
}

data class Share(
    val typeName: String,
    val money: BigDecimal,
    /** Always two decimals; 0 when the total is 0. */
    val percent: BigDecimal,
)

/** The share of each type in one kind, largest amount first. */
fun shares(transactions: List<Transaction>, kind: Kind): List<Share> {
    val total = Sums.of(transactions)[kind]
    return byType(transactions)
        .map { (name, sums) ->
            val money = sums[kind]
            val percent =
                if (total.signum() == 0) {
                    BigDecimal.ZERO
                } else {
                    (money * BigDecimal(100)).divide(total, MathContext.DECIMAL128)
                }
            Share(name, money, percent.setScale(2, RoundingMode.HALF_UP))
        }
        .sortedByDescending { it.money }
}
