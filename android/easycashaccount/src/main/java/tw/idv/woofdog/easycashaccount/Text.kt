// Texts in the current language, and how values are written.
package tw.idv.woofdog.easycashaccount

import android.content.res.Resources
import android.icu.text.Collator
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import java.text.SimpleDateFormat
import java.util.Locale
import tw.idv.woofdog.easycashaccount.ledger.Date
import tw.idv.woofdog.easycashaccount.ledger.Kind
import tw.idv.woofdog.easycashaccount.ledger.LedgerException
import tw.idv.woofdog.easycashaccount.ledger.Money
import tw.idv.woofdog.easycashaccount.ledger.MoneyError
import tw.idv.woofdog.easycashaccount.ledger.NameError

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

@StringRes
fun kindRes(kind: Kind): Int =
    when (kind) {
        Kind.INCOME -> R.string.kind_income
        Kind.EXPENSE -> R.string.kind_expense
        Kind.BUDGET -> R.string.kind_budget
    }

/** The order of the kinds wherever they are offered. */
val KINDS = listOf(Kind.INCOME, Kind.EXPENSE, Kind.BUDGET)

fun amount(value: java.math.BigDecimal): String = Money.display(value)

/** One line of text for places that cannot show more. */
fun singleLine(text: String): String = text.trim().split(Regex("\\s+")).joinToString(" ")

fun Resources.descript(descript: String): String =
    if (descript.isBlank()) getString(R.string.app_untitled) else singleLine(descript)

/**
 * Sorts names the way the language does, for example by strokes in Traditional Chinese, but with
 * Chinese characters after everything else, like the desktop version.
 */
fun sortNames(names: List<String>, locale: Locale): List<String> {
    val collator = Collator.getInstance(locale)
    return names.sortedWith { a, b -> compare(collator, a, b) }
}

private fun compare(collator: Collator, a: String, b: String): Int {
    val left = parts(a).iterator()
    val right = parts(b).iterator()
    while (true) {
        if (!left.hasNext() || !right.hasNext()) {
            return if (left.hasNext() == right.hasNext()) a.compareTo(b)
            else left.hasNext().compareTo(right.hasNext())
        }
        val (aChinese, aPart) = left.next()
        val (bChinese, bPart) = right.next()
        val order =
            aChinese.compareTo(bChinese).takeIf { it != 0 } ?: collator.compare(aPart, bPart)
        if (order != 0) return order
    }
}

/** Splits where Chinese characters start or end, and tells which parts are Chinese. */
private fun parts(text: String): List<Pair<Boolean, String>> {
    val out = ArrayList<Pair<Boolean, String>>()
    var i = 0
    while (i < text.length) {
        val chinese = isChinese(text.codePointAt(i))
        var end = i
        while (end < text.length && isChinese(text.codePointAt(end)) == chinese) {
            end += Character.charCount(text.codePointAt(end))
        }
        out.add(chinese to text.substring(i, end))
        i = end
    }
    return out
}

private fun isChinese(c: Int): Boolean =
    c in 0x3400..0x9fff || c in 0xf900..0xfaff || c in 0x20000..0x3ffff

private const val SQLITE_BUSY = 5
private const val SQLITE_LOCKED = 6
private const val SQLITE_CORRUPT = 11
private const val SQLITE_FULL = 13
private const val SQLITE_NOTADB = 26

fun errorTxt(error: Throwable): Txt =
    when (error) {
        is LedgerException.Sqlite ->
            when (error.code) {
                SQLITE_BUSY,
                SQLITE_LOCKED -> txt(R.string.error_busy)
                SQLITE_FULL -> txt(R.string.error_full)
                SQLITE_CORRUPT,
                SQLITE_NOTADB -> txt(R.string.error_damaged)
                else -> txt(R.string.error_sqlite, "error" to (error.message ?: error.code))
            }
        is LedgerException.Io -> txt(R.string.error_io, "error" to error.message)
        is LedgerException.NotLedger -> txt(R.string.error_not_ledger)
        is LedgerException.TooNew -> txt(R.string.error_too_new)
        is LedgerException.ReadOnly -> txt(R.string.error_read_only)
        is LedgerException.Cancelled -> txt(R.string.error_cancelled)
        is LedgerException.NotFound -> txt(R.string.error_not_found)
        is LedgerException.EmptyType -> txt(R.string.error_empty_type)
        is LedgerException.TypeExists -> txt(R.string.error_type_exists)
        is LedgerException.TypeInUse -> txt(R.string.type_in_use, "count" to error.count)
        is LedgerException.BadTransaction -> txt(R.string.error_bad_transaction, "no" to error.no)
        is LedgerException.FileExists -> txt(R.string.error_file_exists)
        is LedgerException.SameFile -> txt(R.string.error_same_file)
        is LedgerException.FileName -> nameErrorTxt(error.error)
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

fun moneyErrorTxt(error: MoneyError): Txt =
    txt(
        when (error) {
            MoneyError.EMPTY -> R.string.error_money_empty
            MoneyError.NOT_NUMBER -> R.string.error_money_number
            MoneyError.TOO_MANY_DECIMALS -> R.string.error_money_decimals
            MoneyError.TOO_MANY_DIGITS -> R.string.error_money_digits
        },
    )
