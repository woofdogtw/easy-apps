// Questions and their evaluation, see sections 3.2 and 3.3 of `doc/easyvocabook/rust-spec.md`.
//
// Which word and which additional item comes next is up to `Practice.kt`.
package tw.idv.woofdog.easyvocabook.vocab

/** The items that are not forms. */
const val WORD = "word"
const val MEANING = "meaning"
const val TYPE = "trans"

/** How many meanings of other words are offered. */
private const val DISTRACTORS = 3

enum class QuizKind {
    /** Shows a meaning; the word and one more item are to be written. */
    WRITE,

    /** Shows a word; all its meanings are to be chosen. */
    CHOOSE,

    /** Shows a verb; the one with the other transitivity is to be written. */
    PAIR;

    internal fun fits(entry: Entry): Boolean =
        this != PAIR || (entry.transitivity?.opposite != null && entry.form(PAIR_FORM) != null)

    companion object {
        fun of(language: Language): List<QuizKind> =
            if (language == Language.JAPANESE) listOf(WRITE, CHOOSE, PAIR)
            else listOf(WRITE, CHOOSE)
    }
}

private const val PAIR_FORM = PAIR

/** The kinds of questions that the user wants, in any book. */
data class Kinds(val write: Boolean = true, val choose: Boolean = true, val pair: Boolean = true) {
    fun has(kind: QuizKind): Boolean =
        when (kind) {
            QuizKind.WRITE -> write
            QuizKind.CHOOSE -> choose
            QuizKind.PAIR -> pair
        }

    /** The wanted kinds that the language has. All of them if there would be none. */
    internal fun of(language: Language): List<QuizKind> {
        val all = QuizKind.of(language)
        return all.filter { has(it) }.ifEmpty { all }
    }
}

sealed interface Task {
    data class Write(
        val meaning: String,
        /** Shown when verbs of another type have the same meaning. */
        val hint: Transitivity?,
        /** The key of a form, or [TYPE]. */
        val extra: String?,
    ) : Task

    data class Choose(val options: List<String>) : Task

    data object Pair : Task
}

data class Question(
    /** The number of the word. */
    val id: Long,
    val reason: Reason,
    val task: Task,
)

/** What the user has entered. Only what the question asks for is used. */
data class Reply(
    val word: String = "",
    /** The additional form, or the other verb. */
    val form: String = "",
    val transitivity: Transitivity? = null,
    /** Which options are chosen. */
    val chosen: Set<Int> = emptySet(),
)

data class Verdict(
    /** Every item of the question. */
    val items: List<kotlin.Pair<String, Outcome>>,
    /**
     * The word whose forms were expected: that of the question, or one with the same meaning that
     * was written instead.
     */
    val answer: Long,
    /** The verb that was written, but has another type than wanted. */
    val other: Long? = null,
    /** More words with the same meaning. */
    val synonyms: List<Long> = emptyList(),
) {
    val isRight
        get() = items.all { it.second == Outcome.RIGHT }

    val isPartlyRight
        get() = !isRight && items.any { it.second == Outcome.RIGHT }

    val hasGivenUp
        get() = items.any { it.second == Outcome.GAVE_UP }

    /** `null` if it was not asked. */
    fun outcome(item: String): Outcome? = items.firstOrNull { it.first == item }?.second
}

/** Words that can be asked in one of the wanted ways. */
fun askable(entry: Entry, language: Language, kinds: Kinds): Boolean =
    kinds.of(language).any { it.fits(entry) }

/**
 * Selects a word of the scope and what to ask about it. The other words of the book are needed for
 * the hint and the wrong options.
 */
fun next(
    book: List<Word>,
    scope: Iterable<Word>,
    language: Language,
    kinds: Kinds,
    round: Round,
    today: Date,
    random: Random,
): Question? {
    val words = scope.filter { askable(it.entry, language, kinds) }
    val pick = pickWord(words.map { it.id to it.log }, round, today, random) ?: return null
    val word = words.firstOrNull { it.id == pick.id } ?: return null
    val fitting = kinds.of(language).filter { it.fits(word.entry) }
    val kind = fitting[index(fitting.size, random)]
    return Question(word.id, pick.reason, ask(book, word, language, kind, random))
}

private fun index(len: Int, random: Random): Int =
    (random() * len).toInt().coerceAtMost(maxOf(len - 1, 0))

private fun ask(book: List<Word>, word: Word, language: Language, kind: QuizKind, random: Random) =
    when (kind) {
        QuizKind.PAIR -> Task.Pair
        QuizKind.CHOOSE -> Task.Choose(options(book, word.entry, random))
        QuizKind.WRITE -> {
            val meanings = word.entry.meanings
            val meaning = meanings.getOrNull(index(meanings.size, random)) ?: ""
            write(book, word, language, meaning, random)
        }
    }

private fun write(
    book: List<Word>,
    word: Word,
    language: Language,
    meaning: String,
    random: Random,
): Task {
    val entry = word.entry
    val isAmbiguous =
        related(book, meaning).any {
            it.entry.transitivity != null && it.entry.transitivity != entry.transitivity
        }
    val hint = entry.transitivity?.takeIf { isAmbiguous }
    val items =
        language.forms(entry.cls).filter { it == PAIR || entry.form(it) != null }.toMutableList()
    if (entry.transitivity != null && hint == null) items.add(TYPE)
    return Task.Write(meaning, hint, pickItem(items, word.log, random))
}

/** The meanings of the word mixed with some of words that have nothing in common with it. */
private fun options(book: List<Word>, entry: Entry, random: Random): List<String> {
    val others =
        book
            .filter { other ->
                normal(other.entry.word) != normal(entry.word) &&
                    other.entry.meanings.none { it in entry.meanings }
            }
            .flatMap { it.entry.meanings }
            .distinct()
            .toMutableList()
    val options = entry.meanings.toMutableList()
    repeat(minOf(DISTRACTORS, others.size)) {
        // Like `swap_remove`: the last one takes the place of the removed one.
        val i = index(others.size, random)
        val last = others.removeAt(others.size - 1)
        options.add(if (i < others.size) others.set(i, last) else last)
    }
    for (i in options.size - 1 downTo 1) {
        val j = index(i + 1, random)
        val t = options[i]
        options[i] = options[j]
        options[j] = t
    }
    return options
}

private fun related(book: List<Word>, meaning: String): Sequence<Word> =
    book.asSequence().filter { w -> w.entry.meanings.any { it == meaning } }

/** Evaluates a reply, or `null` if the user gave up. */
fun grade(book: List<Word>, word: Word, task: Task, reply: Reply?): Verdict {
    val input = reply ?: Reply()
    val items = ArrayList<kotlin.Pair<String, Outcome>>()
    fun note(item: String, isRight: Boolean) {
        val outcome =
            when {
                reply == null -> Outcome.GAVE_UP
                isRight -> Outcome.RIGHT
                else -> Outcome.WRONG
            }
        items.add(item to outcome)
    }
    when (task) {
        Task.Pair -> {
            val pair = word.entry.form(PAIR)
            note(PAIR, pair != null && isIt(input.form, pair.value, pair.reading))
        }
        is Task.Choose -> {
            val meanings = word.entry.meanings
            note(
                MEANING,
                task.options.withIndex().all { (i, o) -> (i in input.chosen) == (o in meanings) },
            )
        }
        is Task.Write -> {
            val isTyped = { w: Word -> isIt(input.word, w.entry.word, w.entry.reading) }
            val fits = { w: Word -> task.hint == null || w.entry.transitivity == task.hint }
            val typed =
                word.takeIf(isTyped)
                    ?: related(book, task.meaning).filter(fits).firstOrNull(isTyped)
            val answer = typed ?: word
            note(WORD, typed != null)
            task.extra?.let { extra ->
                // Nobody knows the right answer if a synonym lacks it.
                val isUnknown = answer.id != word.id
                val form = answer.entry.form(extra)
                note(
                    extra,
                    when {
                        extra == TYPE ->
                            answer.entry.transitivity?.let { input.transitivity == it } ?: isUnknown
                        form != null -> isIt(input.form, form.value, form.reading)
                        else -> isUnknown || normal(input.form).isEmpty()
                    },
                )
            }
            val other =
                if (typed == null) {
                    related(book, task.meaning).filter { !fits(it) }.firstOrNull(isTyped)?.id
                } else null
            val synonyms = related(book, task.meaning).map { it.id }.filter { it != answer.id }
            return Verdict(items, answer.id, other, synonyms.toList())
        }
    }
    return Verdict(items, word.id)
}

/** Both the writing and the reading are right. */
private fun isIt(input: String, value: String, reading: String): Boolean {
    val text = normal(input)
    return text.isNotEmpty() && (text == normal(value) || text == normal(reading))
}

/** `trim` removes ideographic spaces too. */
private fun normal(text: String): String = text.trim().lowercase()
