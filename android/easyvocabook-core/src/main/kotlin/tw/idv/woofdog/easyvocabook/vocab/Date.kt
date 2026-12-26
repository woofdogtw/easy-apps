// Dates and times as stored in the database: `YYYYMMDDhhmmss` as a decimal number, in the time of
// the place where the user was.
package tw.idv.woofdog.easyvocabook.vocab

import java.time.DateTimeException
import java.time.LocalDate
import java.time.LocalDateTime
import java.util.Locale

private val EPOCH = LocalDate.of(1970, 1, 1)

/** `YYYYMMDD`. Keeps the stored value, even if there is no such date. */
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

    /**
     * Counts days, to tell how far two dates are apart. Dates that do not exist count from the
     * start of their month.
     */
    fun number(): Long {
        val first = Date(year * 10000 + month.coerceIn(1, 12) * 100 + 1).toLocalDate() ?: EPOCH
        return first.toEpochDay() + day - 1
    }

    override fun compareTo(other: Date) = value.compareTo(other.value)

    /** `yyyy-MM-dd` */
    override fun toString() = "%04d-%02d-%02d".format(Locale.ROOT, year, month, day)

    companion object {
        fun of(year: Int, month: Int, day: Int): Date? =
            Date(year * 10000 + month * 100 + day).takeIf { it.toLocalDate() != null }

        fun of(date: LocalDate) = Date(date.year * 10000 + date.monthValue * 100 + date.dayOfMonth)

        fun today() = of(LocalDate.now())
    }
}

/** `YYYYMMDDhhmmss`. Keeps the stored value too. */
@JvmInline
value class Moment(val value: Long) : Comparable<Moment> {
    // Values from the database have been checked, and the others come from a date.
    val date
        get() = Date((value / 1_000_000).toInt())

    val hour
        get() = value / 10_000 % 100

    val minute
        get() = value / 100 % 100

    fun nextSecond(): Moment {
        val time = value % 1_000_000
        val seconds = time / 10_000 * 3600 + time / 100 % 100 * 60 + time % 100 + 1
        if (seconds >= 24 * 3600) {
            val tomorrow = date.toLocalDate()?.plusDays(1)?.let { Date.of(it) }
            return of(tomorrow ?: date, 0, 0, 0)
        }
        return of(date, seconds / 3600, seconds / 60 % 60, seconds % 60)
    }

    override fun compareTo(other: Moment) = value.compareTo(other.value)

    /** `yyyy-MM-dd hh:mm:ss` */
    override fun toString() =
        "%s %02d:%02d:%02d".format(Locale.ROOT, date, hour, minute, value % 100)

    companion object {
        fun of(date: Date, hour: Long, minute: Long, second: Long) =
            Moment(date.value * 1_000_000L + hour * 10_000 + minute * 100 + second)

        fun now(): Moment {
            val now = LocalDateTime.now()
            return of(
                Date.of(now.toLocalDate()),
                now.hour.toLong(),
                now.minute.toLong(),
                now.second.toLong(),
            )
        }

        /** `null` when it cannot be a date and time at all. */
        internal fun fromDb(value: Long): Moment? {
            val date = value / 1_000_000
            // From the year 1 on. Less digits are not a date and time.
            return Moment(value).takeIf { date in 10101..Int.MAX_VALUE }
        }
    }
}
