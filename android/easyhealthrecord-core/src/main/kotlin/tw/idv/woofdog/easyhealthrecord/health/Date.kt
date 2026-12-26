// Dates and times as stored in the database: `YYYYMMDDhhmmss` as a decimal number.
package tw.idv.woofdog.easyhealthrecord.health

import java.time.DateTimeException
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.util.Locale

/**
 * `YYYYMMDD`. Keeps the stored value: dates that do not exist (such as 20230231) can still be read
 * and written back, only not converted.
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

        /** The day of a number of minutes given by [Moment.minutes]. */
        fun fromMinutes(minutes: Long): Date? =
            try {
                of(EPOCH.plusDays(Math.floorDiv(minutes, 1440L)))
            } catch (_: DateTimeException) {
                null
            }
    }
}

private val EPOCH = LocalDate.of(1970, 1, 1)

/** `YYYYMMDDhhmmss` in the time of the place where it was measured. Keeps the stored value too. */
@JvmInline
value class Moment(val value: Long) : Comparable<Moment> {
    val date
        // Values from the database have been checked, and the others come from a date.
        get() = Date((value / 1_000_000).toInt())

    val hour
        get() = value / 10_000 % 100

    val minute
        get() = value / 100 % 100

    /** The time of the day for the field; damaged ones are midnight. */
    fun time(): LocalTime =
        try {
            LocalTime.of(hour.toInt(), minute.toInt())
        } catch (_: DateTimeException) {
            LocalTime.MIDNIGHT
        }

    /** The minutes since some fixed time, for the place in a chart. */
    fun minutes(): Long? {
        val day = date.toLocalDate() ?: return null
        return day.toEpochDay() * 1440 + hour * 60 + minute
    }

    override fun compareTo(other: Moment) = value.compareTo(other.value)

    /** `yyyy-MM-dd hh:mm` */
    override fun toString() = "%s %02d:%02d".format(Locale.ROOT, date, hour, minute)

    companion object {
        /** The program works with minutes; other versions may have stored seconds. */
        fun of(date: Date, hour: Int, minute: Int) =
            Moment(date.value * 1_000_000L + hour * 10_000L + minute * 100L)

        /** The current minute. */
        fun now(): Moment {
            val now = LocalDateTime.now()
            return of(Date.of(now.toLocalDate()), now.hour, now.minute)
        }

        /** `null` when it cannot be a date and time at all. */
        internal fun fromDb(value: Long): Moment? {
            val date = value / 1_000_000
            // From the year 1 on. Less digits are not a date and time.
            return Moment(value).takeIf { date in 10101..Int.MAX_VALUE }
        }
    }
}
