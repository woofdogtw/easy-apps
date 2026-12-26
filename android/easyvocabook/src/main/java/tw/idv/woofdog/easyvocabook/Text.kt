// Texts in the current language, and how values are written. The names of classes, forms and the
// like follow rust/apps/easyvocabook/src/ui/text.rs.
package tw.idv.woofdog.easyvocabook

import android.content.res.Resources
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalResources
import java.text.SimpleDateFormat
import java.util.Locale
import tw.idv.woofdog.easyvocabook.vocab.Band
import tw.idv.woofdog.easyvocabook.vocab.Date
import tw.idv.woofdog.easyvocabook.vocab.Group
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.NameError
import tw.idv.woofdog.easyvocabook.vocab.SortBy
import tw.idv.woofdog.easyvocabook.vocab.Transitivity
import tw.idv.woofdog.easyvocabook.vocab.VerbGroup
import tw.idv.woofdog.easyvocabook.vocab.VocabException
import tw.idv.woofdog.easyvocabook.vocab.Word
import tw.idv.woofdog.easyvocabook.vocab.WordClass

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

/** A Unix time in the time zone of the user. New books have not been changed yet. */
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

/** A number of things, with thousands separators. */
fun count(count: Int): String = "%,d".format(Locale.ROOT, count)

/** Half a percent is rounded up, in spite of the errors of adding fractions. */
fun percent(skill: Double?): String =
    if (skill == null) "\u2014" else "${Math.round(skill * 100 + 1e-7)}%"

/** One line of text for places that cannot show more. */
fun singleLine(text: String): String = text.trim().split(Regex("\\s+")).joinToString(" ")

fun Resources.descript(descript: String): String =
    if (descript.isBlank()) getString(R.string.app_untitled) else singleLine(descript)

/** Several meanings in one line. */
fun Resources.meanings(meanings: List<String>): String =
    meanings.joinToString(getString(R.string.book_and))

// Resource names are not looked up at run time, so that shrinking keeps every text.

@StringRes
fun languageRes(language: Language): Int =
    when (language) {
        Language.ENGLISH -> R.string.language_en
        Language.JAPANESE -> R.string.language_ja
        Language.OTHER -> R.string.language_other
    }

@StringRes
fun readingRes(language: Language): Int =
    when (language) {
        Language.ENGLISH -> R.string.reading_en
        Language.JAPANESE -> R.string.reading_ja
        Language.OTHER -> R.string.reading_other
    }

private val CLASSES =
    mapOf(
        "noun" to R.string.class_noun,
        "verb" to R.string.class_verb,
        "adjective" to R.string.class_adjective,
        "adverb" to R.string.class_adverb,
        "pronoun" to R.string.class_pronoun,
        "preposition" to R.string.class_preposition,
        "conjunction" to R.string.class_conjunction,
        "interjection" to R.string.class_interjection,
        "i-adj" to R.string.class_i_adj,
        "na-adj" to R.string.class_na_adj,
        "particle" to R.string.class_particle,
        "aux-verb" to R.string.class_aux_verb,
        "other" to R.string.class_other,
    )

private val SHORT =
    mapOf(
        Language.ENGLISH to
            mapOf(
                "noun" to R.string.short_en_noun,
                "verb" to R.string.short_en_verb,
                "adjective" to R.string.short_en_adjective,
                "adverb" to R.string.short_en_adverb,
                "pronoun" to R.string.short_en_pronoun,
                "preposition" to R.string.short_en_preposition,
                "conjunction" to R.string.short_en_conjunction,
                "interjection" to R.string.short_en_interjection,
                "other" to R.string.short_en_other,
            ),
        Language.JAPANESE to
            mapOf(
                "noun" to R.string.short_ja_noun,
                "verb" to R.string.short_ja_verb,
                "i-adj" to R.string.short_ja_i_adj,
                "na-adj" to R.string.short_ja_na_adj,
                "adverb" to R.string.short_ja_adverb,
                "particle" to R.string.short_ja_particle,
                "aux-verb" to R.string.short_ja_aux_verb,
                "conjunction" to R.string.short_ja_conjunction,
                "other" to R.string.short_ja_other,
            ),
        Language.OTHER to
            mapOf(
                "noun" to R.string.short_other_noun,
                "verb" to R.string.short_other_verb,
                "adjective" to R.string.short_other_adjective,
                "adverb" to R.string.short_other_adverb,
                "other" to R.string.short_other_other,
            ),
    )

private val FORMS =
    mapOf(
        "past_tense" to R.string.form_past_tense,
        "past_participle" to R.string.form_past_participle,
        "gerund" to R.string.form_gerund,
        "plural" to R.string.form_plural,
        "comparative" to R.string.form_comparative,
        "superlative" to R.string.form_superlative,
        "masu_form" to R.string.form_masu_form,
        "te_form" to R.string.form_te_form,
        "nai_form" to R.string.form_nai_form,
        "transitive_pair" to R.string.form_transitive_pair,
        "negative" to R.string.form_negative,
        "past" to R.string.form_past,
    )

/** A part of speech. Empty when it is not known. */
fun Resources.classText(language: Language, cls: String): String =
    when {
        cls.isEmpty() -> getString(R.string.class_none)
        // Japanese grammar has another name for it.
        language == Language.JAPANESE && cls == "conjunction" ->
            getString(R.string.class_connective)
        cls in language.classes -> CLASSES[cls]?.let(::getString) ?: cls
        else -> cls
    }

/** The part of speech, or the type of a Japanese verb. */
fun Resources.classOf(word: Word, language: Language): String =
    groupText(Group.OfClass(WordClass.of(word, language)), language)

/** The same for places that have only a little room. */
fun Resources.badge(word: Word, language: Language): String =
    when (val cls = WordClass.of(word, language)) {
        is WordClass.Verb -> getString(transitivityShortRes(cls.transitivity))
        is WordClass.Other -> SHORT[language]?.get(cls.cls)?.let(::getString) ?: cls.cls
    }

@StringRes
fun transitivityRes(t: Transitivity): Int =
    when (t) {
        Transitivity.INTRANSITIVE -> R.string.transitivity_intransitive
        Transitivity.TRANSITIVE -> R.string.transitivity_transitive
        Transitivity.BOTH -> R.string.transitivity_ambitransitive
    }

@StringRes
fun transitivityShortRes(t: Transitivity): Int =
    when (t) {
        Transitivity.INTRANSITIVE -> R.string.transitivity_short_intransitive
        Transitivity.TRANSITIVE -> R.string.transitivity_short_transitive
        Transitivity.BOTH -> R.string.transitivity_short_ambitransitive
    }

@StringRes
fun verbGroupRes(group: VerbGroup): Int =
    when (group) {
        VerbGroup.GODAN -> R.string.verb_group_godan
        VerbGroup.ICHIDAN -> R.string.verb_group_ichidan
        VerbGroup.IRREGULAR -> R.string.verb_group_irregular
    }

/** The name of a form. Those that the user has added have their own. */
fun Resources.formName(label: String): String = FORMS[label]?.let(::getString) ?: label

/** The opposite of [formName]: what to store for a name that the user has entered. */
fun Resources.formLabel(name: String): String {
    val trimmed = name.trim()
    return FORMS.entries.firstOrNull { getString(it.value) == trimmed }?.key ?: trimmed
}

/** Any key that is stored in a file, or a name given by the user, for the CSV export. */
fun Resources.term(language: Language, key: String): String {
    Transitivity.fromKey(key)?.let {
        return getString(transitivityRes(it))
    }
    VerbGroup.fromKey(key)?.let {
        return getString(verbGroupRes(it))
    }
    return if (key in FORMS) formName(key) else classText(language, key)
}

@StringRes
fun sortRes(by: SortBy): Int =
    when (by) {
        SortBy.WORD -> R.string.sort_word
        SortBy.CLASS -> R.string.sort_class
        SortBy.SKILL -> R.string.sort_skill
        SortBy.CREATED -> R.string.sort_created
    }

@StringRes
fun bandRes(band: Band): Int =
    when (band) {
        Band.NEW -> R.string.band_new
        Band.WEAK -> R.string.band_weak
        Band.KNOWN -> R.string.band_known
        Band.FIRM -> R.string.band_firm
    }

/** The header of a part of the list. */
fun Resources.groupText(group: Group, language: Language): String =
    when (group) {
        is Group.Initial -> group.letter ?: "#"
        is Group.OfClass ->
            when (val cls = group.cls) {
                is WordClass.Verb -> getString(transitivityRes(cls.transitivity))
                is WordClass.Other -> classText(language, cls.cls)
            }
        is Group.OfBand -> getString(bandRes(group.band))
        is Group.Month -> monthText(group.month)
    }

private const val SQLITE_BUSY = 5
private const val SQLITE_LOCKED = 6
private const val SQLITE_CORRUPT = 11
private const val SQLITE_FULL = 13
private const val SQLITE_NOTADB = 26

fun errorTxt(error: Throwable): Txt =
    when (error) {
        is VocabException.Sqlite ->
            when (error.code) {
                SQLITE_BUSY,
                SQLITE_LOCKED -> txt(R.string.error_busy)
                SQLITE_FULL -> txt(R.string.error_full)
                SQLITE_CORRUPT,
                SQLITE_NOTADB -> txt(R.string.error_damaged)
                else -> txt(R.string.error_sqlite, "error" to (error.message ?: error.code))
            }
        is VocabException.Io -> txt(R.string.error_io, "error" to error.message)
        is VocabException.NotOurs -> txt(R.string.error_not_ours)
        is VocabException.TooNew -> txt(R.string.error_too_new)
        is VocabException.OtherLanguage -> txt(R.string.error_other_language)
        is VocabException.Cancelled -> txt(R.string.error_cancelled)
        is VocabException.NotFound -> txt(R.string.error_not_found)
        is VocabException.BadWord -> txt(R.string.error_bad_word, "id" to error.id)
        is VocabException.FileExists -> txt(R.string.error_file_exists)
        is VocabException.SameFile -> txt(R.string.error_same_file)
        is VocabException.FileName -> nameErrorTxt(error.error)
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
