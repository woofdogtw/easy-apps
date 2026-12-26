// Dates as stored in the database: `YYYY * 10000 + MM * 100 + DD`.
package tw.idv.woofdog.easycashaccount.ledger

import java.time.DateTimeException
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.Locale

/**
 * Keeps the stored value. Dates that do not exist (such as 20230231) can still be read and written
 * back, only not converted.
 */
@JvmInline
value class Date(val value: Int) : Comparable<Date> {
    val year
        get() = value / 10000

    val month
        get() = value / 100 % 100

    val day
        get() = value % 100

    /** `YYYYMM`, for grouping by month. */
    val yearMonth
        get() = value / 100

    fun toLocalDate(): LocalDate? {
        if (value <= 0) return null
        return try {
            LocalDate.of(year, month, day)
        } catch (_: DateTimeException) {
            null
        }
    }

    override fun compareTo(other: Date) = value.compareTo(other.value)

    /** `yyyy-MM-dd` */
    override fun toString() = "%04d-%02d-%02d".format(Locale.ROOT, year, month, day)

    companion object {
        fun of(year: Int, month: Int, day: Int): Date? =
            Date(year * 10000 + month * 100 + day).takeIf { it.toLocalDate() != null }

        fun of(date: LocalDate) = Date(date.year * 10000 + date.monthValue * 100 + date.dayOfMonth)

        fun today() = of(LocalDate.now())

        /**
         * Version 1 stores the Unix time of local midnight.
         *
         * The WinRT version converts in UTC, which is a day early in Taiwan. This follows
         * `schema.md` and the Qt version and uses local time.
         */
        fun fromV1(seconds: Long, zone: ZoneId): Date? =
            try {
                of(Instant.ofEpochSecond(seconds).atZone(zone).toLocalDate())
            } catch (_: DateTimeException) {
                null
            } catch (_: ArithmeticException) {
                null
            }
    }
}
