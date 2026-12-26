// Amounts. The database stores `REAL`, but all arithmetic is decimal, so that 0.1 + 0.2 is not
// 0.30000000000000004.
package tw.idv.woofdog.easycashaccount.ledger

import java.math.BigDecimal
import java.math.RoundingMode

enum class MoneyError {
    EMPTY,
    NOT_NUMBER,
    TOO_MANY_DECIMALS,
    TOO_MANY_DIGITS,
}

class MoneyResult private constructor(val value: BigDecimal?, val error: MoneyError?) {
    companion object {
        fun ok(value: BigDecimal) = MoneyResult(value, null)

        fun err(error: MoneyError) = MoneyResult(null, error)
    }
}

object Money {
    const val MAX_INTEGER_DIGITS = 12
    const val MAX_DECIMALS = 3

    /**
     * The largest value accepted from a database. It is far beyond what can be entered: it only
     * rejects damaged data and guarantees that sums cannot overflow.
     */
    private const val LIMIT = 1e18

    /** Checks an amount entered by the user. */
    fun parse(input: String): MoneyResult {
        val text = input.trim()
        if (text.isEmpty()) return MoneyResult.err(MoneyError.EMPTY)
        val digits = text.removePrefix("-")
        val dot = digits.indexOf('.')
        val integer = if (dot < 0) digits else digits.substring(0, dot)
        val decimals = if (dot < 0) null else digits.substring(dot + 1)
        val isNumber = { s: String -> s.isNotEmpty() && s.all { it in '0'..'9' } }
        if (!isNumber(integer) || (decimals != null && !isNumber(decimals))) {
            return MoneyResult.err(MoneyError.NOT_NUMBER)
        }
        if (decimals != null && decimals.length > MAX_DECIMALS) {
            return MoneyResult.err(MoneyError.TOO_MANY_DECIMALS)
        }
        if (integer.length > MAX_INTEGER_DIGITS) {
            return MoneyResult.err(MoneyError.TOO_MANY_DIGITS)
        }
        return MoneyResult.ok(BigDecimal(text).stripTrailingZeros())
    }

    /** Goes through the shortest decimal representation, so 0.1 in the database is exactly 0.1. */
    fun fromReal(value: Double): BigDecimal? {
        if (!value.isFinite() || kotlin.math.abs(value) > LIMIT) return null
        return BigDecimal(value.toString()).stripTrailingZeros()
    }

    /** [BigDecimal.toDouble] gives the nearest value, which is the `REAL` that was read. */
    fun toReal(value: BigDecimal): Double = value.toDouble()

    /** Rounds half away from zero to three decimals and drops trailing zeros. */
    fun round(value: BigDecimal): BigDecimal =
        value.setScale(MAX_DECIMALS, RoundingMode.HALF_UP).stripTrailingZeros()

    /** Text for input fields, such as `-1234.5`. */
    fun plain(value: BigDecimal): String = round(value).toPlainString()

    /** Text for lists and statistics, with thousands separators, such as `-1,234.5`. */
    fun display(value: BigDecimal): String {
        val text = plain(value)
        val sign = if (text.startsWith("-")) "-" else ""
        val unsigned = text.removePrefix("-")
        val dot = unsigned.indexOf('.')
        val integer = if (dot < 0) unsigned else unsigned.substring(0, dot)
        val decimals = if (dot < 0) "" else unsigned.substring(dot)
        val out = StringBuilder(sign)
        integer.forEachIndexed { i, c ->
            if (i > 0 && (integer.length - i) % 3 == 0) out.append(',')
            out.append(c)
        }
        return out.append(decimals).toString()
    }
}
