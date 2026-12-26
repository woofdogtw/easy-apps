// Measured values. The database stores `REAL`, but averages are calculated in decimal, so that they
// do not show errors of binary fractions.
package tw.idv.woofdog.easyhealthrecord.health

import java.math.BigDecimal
import java.math.RoundingMode

enum class NumberError {
    /** A required value is empty or 0. */
    MISSING,
    NOT_NUMBER,
    NOT_INTEGER,
    TOO_MANY_DECIMALS,
    TOO_MANY_DIGITS,
}

class NumberResult private constructor(val value: BigDecimal?, val error: NumberError?) {
    companion object {
        fun ok(value: BigDecimal) = NumberResult(value, null)

        fun err(error: NumberError) = NumberResult(null, error)
    }
}

object Numbers {
    const val MAX_INTEGER_DIGITS = 6
    const val MAX_DECIMALS = 2

    /**
     * The largest value accepted from a database. It is far beyond what can be entered: it only
     * rejects damaged data and guarantees that sums cannot overflow.
     */
    private const val LIMIT = 1e12

    /** Checks a value entered by the user. Empty is 0, which means not measured. */
    fun parse(input: String, field: Field): NumberResult {
        val text = input.trim()
        val dot = text.indexOf('.')
        val integer = if (dot < 0) text else text.substring(0, dot)
        val decimals = if (dot < 0) null else text.substring(dot + 1)
        val isNumber = { s: String -> s.isNotEmpty() && s.all { it in '0'..'9' } }
        val value =
            when {
                text.isEmpty() -> BigDecimal.ZERO
                !isNumber(integer) || (decimals != null && !isNumber(decimals)) ->
                    return NumberResult.err(NumberError.NOT_NUMBER)
                field.integer && decimals != null ->
                    return NumberResult.err(NumberError.NOT_INTEGER)
                decimals != null && decimals.length > MAX_DECIMALS ->
                    return NumberResult.err(NumberError.TOO_MANY_DECIMALS)
                integer.length > MAX_INTEGER_DIGITS ->
                    return NumberResult.err(NumberError.TOO_MANY_DIGITS)
                else -> BigDecimal(text)
            }
        if (field.required && value.signum() == 0) return NumberResult.err(NumberError.MISSING)
        return NumberResult.ok(value)
    }

    /** Goes through the shortest decimal representation, so 0.1 in the database is exactly 0.1. */
    fun fromReal(value: Double): BigDecimal? {
        if (!value.isFinite() || kotlin.math.abs(value) > LIMIT) return null
        return normalize(BigDecimal(value.toString()))
    }

    /** [BigDecimal.toDouble] gives the nearest value, which is the `REAL` that was read. */
    fun toReal(value: BigDecimal): Double = value.toDouble()

    /** Without trailing zeros, but never in the exponent form, which would be `6E+1` for 60. */
    fun normalize(value: BigDecimal): BigDecimal {
        val stripped = value.stripTrailingZeros()
        return if (stripped.scale() < 0) stripped.setScale(0) else stripped
    }

    /** Rounds half up to two decimals and drops trailing zeros. */
    fun round(value: BigDecimal): BigDecimal =
        normalize(value.setScale(MAX_DECIMALS, RoundingMode.HALF_UP))

    /** Text for input fields. What has not been measured is empty. */
    fun plain(value: BigDecimal): String =
        if (value.signum() == 0) "" else round(value).toPlainString()

    /** The decimals that are needed to show all of the values. */
    fun decimals(values: Iterable<BigDecimal>): Int = values.maxOfOrNull { round(it).scale() } ?: 0

    /** Text with a fixed number of decimals, so that the points of a column are in one line. */
    fun fixed(value: BigDecimal, decimals: Int): String =
        value.setScale(decimals, RoundingMode.HALF_UP).toPlainString()
}
