// Texts in the current language, and how values are written.
package tw.idv.woofdog.easyhealthrecord

import android.content.res.Resources
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import java.math.BigDecimal
import java.text.SimpleDateFormat
import java.util.Locale
import tw.idv.woofdog.easyhealthrecord.health.Date
import tw.idv.woofdog.easyhealthrecord.health.Field
import tw.idv.woofdog.easyhealthrecord.health.HealthException
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.Meal
import tw.idv.woofdog.easyhealthrecord.health.Moment
import tw.idv.woofdog.easyhealthrecord.health.NameError
import tw.idv.woofdog.easyhealthrecord.health.NumberError
import tw.idv.woofdog.easyhealthrecord.health.Numbers

/**
 * A text that is looked up when it is shown, so that it follows the language. The model makes
 * these; only the screen has the resources of the current language.
 */
sealed interface Txt {
    fun resolve(res: Resources): String

    class Res(@param:StringRes val id: Int, val args: List<Pair<String, Any?>>) : Txt {
        override fun resolve(res: Resources): String = res.tr(id, *args.toTypedArray())
    }

    class Plain(val text: String) : Txt {
        override fun resolve(res: Resources): String = text
    }
}

fun txt(@StringRes id: Int, vararg args: Pair<String, Any?>): Txt = Txt.Res(id, args.toList())

/** Fills in the named placeholders of rust-i18n, such as `%{count}`. A value may be a [Txt]. */
fun Resources.tr(@StringRes id: Int, vararg args: Pair<String, Any?>): String {
    var text = getString(id)
    for ((name, value) in args) {
        val shown = if (value is Txt) value.resolve(this) else value.toString()
        text = text.replace("%{$name}", shown)
    }
    return text
}

@Composable
fun tr(@StringRes id: Int, vararg args: Pair<String, Any?>): String =
    LocalResources.current.tr(id, *args)

@Composable fun Txt.text(): String = resolve(LocalResources.current)

fun dateText(date: Date): String = "${date.year}/${date.month}/${date.day}"

/** A Unix time in the time zone of the user. New databases have not been changed yet. */
fun timeText(seconds: Long): String =
    if (seconds <= 0) "-"
    else SimpleDateFormat("yyyy/M/d HH:mm", Locale.ROOT).format(java.util.Date(seconds * 1000))

private val MONTHS =
    intArrayOf(
        R.string.month_m1,
        R.string.month_m2,
        R.string.month_m3,
        R.string.month_m4,
        R.string.month_m5,
        R.string.month_m6,
        R.string.month_m7,
        R.string.month_m8,
        R.string.month_m9,
        R.string.month_m10,
        R.string.month_m11,
        R.string.month_m12,
    )

fun Resources.monthName(yearMonth: Int): String =
    MONTHS.getOrNull(yearMonth % 100 - 1)?.let(::getString) ?: ""

fun Resources.monthText(yearMonth: Int): String =
    tr(R.string.book_month, "year" to yearMonth / 100, "month" to monthName(yearMonth))

/** The order of the tabs. */
val KINDS = listOf(Kind.WEIGHT, Kind.PRESSURE, Kind.GLUCOSE)

@StringRes
fun kindRes(kind: Kind): Int =
    when (kind) {
        Kind.WEIGHT -> R.string.kind_weight
        Kind.PRESSURE -> R.string.kind_pressure
        Kind.GLUCOSE -> R.string.kind_glucose
    }

@DrawableRes
fun kindIcon(kind: Kind): Int =
    when (kind) {
        Kind.WEIGHT -> R.drawable.ic_weight
        Kind.PRESSURE -> R.drawable.ic_heart_pulse
        Kind.GLUCOSE -> R.drawable.ic_droplet
    }

@StringRes
fun mealRes(meal: Meal): Int =
    when (meal) {
        Meal.NORMAL -> R.string.meal_normal
        Meal.BEFORE -> R.string.meal_before
        Meal.AFTER -> R.string.meal_after
    }

// Resource names are not looked up at run time, so that shrinking keeps every text.

@StringRes
fun fieldRes(field: Field): Int =
    when (field.name) {
        "weight" -> R.string.field_weight
        "fat" -> R.string.field_fat
        "int_fat" -> R.string.field_int_fat
        "bmi" -> R.string.field_bmi
        "wc" -> R.string.field_wc
        "bone" -> R.string.field_bone
        "muscle" -> R.string.field_muscle
        "water" -> R.string.field_water
        "metabolic" -> R.string.field_metabolic
        "age" -> R.string.field_age
        "systolic" -> R.string.field_systolic
        "diastolic" -> R.string.field_diastolic
        "pulse" -> R.string.field_pulse
        "glucose" -> R.string.field_glucose
        else -> R.string.field_comment
    }

/** The name in a narrow column, where `|` is where it may break. */
@StringRes
fun shortRes(field: Field): Int =
    when (field.name) {
        "weight" -> R.string.short_weight
        "fat" -> R.string.short_fat
        "int_fat" -> R.string.short_int_fat
        "bmi" -> R.string.short_bmi
        "wc" -> R.string.short_wc
        "bone" -> R.string.short_bone
        "muscle" -> R.string.short_muscle
        "water" -> R.string.short_water
        "metabolic" -> R.string.short_metabolic
        "age" -> R.string.short_age
        "systolic" -> R.string.short_systolic
        "diastolic" -> R.string.short_diastolic
        "pulse" -> R.string.short_pulse
        "glucose" -> R.string.short_glucose
        else -> fieldRes(field)
    }

/** The database does not know which of the units is used, so both are shown. */
@StringRes
fun unitRes(field: Field): Int? =
    when (field.name) {
        "weight" -> R.string.unit_weight
        "fat" -> R.string.unit_fat
        "wc" -> R.string.unit_wc
        "bone" -> R.string.unit_bone
        "muscle" -> R.string.unit_muscle
        "water" -> R.string.unit_water
        "metabolic" -> R.string.unit_metabolic
        "systolic" -> R.string.unit_systolic
        "diastolic" -> R.string.unit_diastolic
        "pulse" -> R.string.unit_pulse
        "glucose" -> R.string.unit_glucose
        else -> null
    }

fun momentText(moment: Moment): String =
    "%s %02d:%02d".format(Locale.ROOT, dateText(moment.date), moment.hour, moment.minute)

/** The main values of a record, for example `120/80`. */
fun brief(kind: Kind, values: List<BigDecimal>): String =
    kind.fields
        .zip(values)
        .filter { it.first.required }
        .joinToString("/") {
            Numbers.plain(it.second)
        }

/** A number of things, with thousands separators. */
fun count(count: Int): String = "%,d".format(Locale.ROOT, count)

/** One line of text for places that cannot show more. */
fun singleLine(text: String): String = text.trim().split(Regex("\\s+")).joinToString(" ")

fun Resources.descript(descript: String): String =
    if (descript.isBlank()) getString(R.string.app_untitled) else singleLine(descript)

private const val SQLITE_BUSY = 5
private const val SQLITE_LOCKED = 6
private const val SQLITE_CORRUPT = 11
private const val SQLITE_FULL = 13
private const val SQLITE_NOTADB = 26

fun errorTxt(error: Throwable): Txt =
    when (error) {
        is HealthException.Sqlite ->
            when (error.code) {
                SQLITE_BUSY,
                SQLITE_LOCKED -> txt(R.string.error_busy)
                SQLITE_FULL -> txt(R.string.error_full)
                SQLITE_CORRUPT,
                SQLITE_NOTADB -> txt(R.string.error_damaged)
                else -> txt(R.string.error_sqlite, "error" to (error.message ?: error.code))
            }
        is HealthException.Io -> txt(R.string.error_io, "error" to error.message)
        is HealthException.NotOurs -> txt(R.string.error_not_ours)
        is HealthException.TooNew -> txt(R.string.error_too_new)
        is HealthException.ReadOnly -> txt(R.string.error_read_only)
        is HealthException.Cancelled -> txt(R.string.error_cancelled)
        is HealthException.NotFound -> txt(R.string.error_not_found)
        is HealthException.BadRecord -> txt(R.string.error_bad_record, "id" to error.id)
        is HealthException.FileExists -> txt(R.string.error_file_exists)
        is HealthException.SameFile -> txt(R.string.error_same_file)
        is HealthException.FileName -> nameErrorTxt(error.error)
        is java.io.IOException -> txt(R.string.error_io, "error" to error.message)
        else -> txt(R.string.error_io, "error" to (error.message ?: error.toString()))
    }

fun nameErrorTxt(error: NameError): Txt =
    txt(
        when (error) {
            NameError.EMPTY -> R.string.error_name_empty
            NameError.FORBIDDEN -> R.string.error_name_forbidden
            NameError.RESERVED -> R.string.error_name_reserved
            NameError.TOO_LONG -> R.string.error_name_too_long
        },
    )

fun numberErrorTxt(error: NumberError): Txt =
    txt(
        when (error) {
            NumberError.MISSING -> R.string.error_number_missing
            NumberError.NOT_NUMBER -> R.string.error_number
            NumberError.NOT_INTEGER -> R.string.error_number_integer
            NumberError.TOO_MANY_DECIMALS -> R.string.error_number_decimals
            NumberError.TOO_MANY_DIGITS -> R.string.error_number_digits
        },
    )
