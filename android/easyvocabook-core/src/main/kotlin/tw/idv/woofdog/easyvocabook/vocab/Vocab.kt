// The words: database access, practice, conjugation and CSV. It does not use Android, so the tests
// run on the JVM. Errors are types only; the UI turns them into texts in the current language.
package tw.idv.woofdog.easyvocabook.vocab

data class Form(
    /** A key of [Language.forms], or a name given by the user. */
    val label: String,
    val value: String,
    val reading: String = "",
)

data class Sentence(val text: String, val translation: String = "")

/** The content of a word, as entered by the user. */
data class Entry(
    val word: String = "",
    val reading: String = "",
    /** A key of [Language.classes], or empty. */
    val cls: String = "",
    /** The first one is the main meaning. */
    val meanings: List<String> = emptyList(),
    val note: String = "",
    val transitivity: Transitivity? = null,
    val group: VerbGroup? = null,
    val forms: List<Form> = emptyList(),
    val sentences: List<Sentence> = emptyList(),
    val tags: List<String> = emptyList(),
) {
    /** Removes spaces around the texts, and what is empty or repeated. */
    fun tidy(): Entry =
        copy(
            word = word.trim(),
            reading = reading.trim(),
            note = note.trim(),
            meanings = distinct(meanings),
            tags = distinct(tags),
            forms =
                forms
                    .map { Form(it.label.trim(), it.value.trim(), it.reading.trim()) }
                    .filter { it.value.isNotEmpty() || it.reading.isNotEmpty() },
            sentences =
                sentences
                    .map { Sentence(it.text.trim(), it.translation.trim()) }
                    .filter { it.text.isNotEmpty() },
        )

    /** `null` if it is empty too. */
    fun form(label: String): Form? = forms.firstOrNull {
        it.label == label && !(it.value.isEmpty() && it.reading.isEmpty())
    }

    /** Whether both are the same word. The same spelling as another part of speech is not. */
    fun isSame(other: Entry): Boolean = key == other.key

    internal val key
        get() = Triple(word.trim().lowercase(), reading.trim(), cls)

    /** Adds what is new in another entry of the same word: tags, meanings and sentences. */
    fun absorb(other: Entry): Entry =
        copy(
            meanings = distinct(meanings + other.meanings),
            tags = distinct(tags + other.tags),
            sentences =
                sentences + other.sentences.filter { s -> sentences.none { it.text == s.text } },
        )
}

/** The texts without spaces around them, each one once and in the same order. */
internal fun distinct(texts: Iterable<String>): List<String> =
    texts.map { it.trim() }.filter { it.isNotEmpty() }.distinct()

enum class Outcome(val db: Int) {
    WRONG(0),
    RIGHT(1),

    /** The user has looked at the answer. */
    GAVE_UP(2);

    companion object {
        fun fromDb(n: Long): Outcome? = entries.firstOrNull { it.db.toLong() == n }
    }
}

/** One item of an answered question. The items of one question have the same time. */
data class Answer(
    val time: Moment,
    /** [WORD], [MEANING], [TYPE] or the key of a form. */
    val item: String,
    val outcome: Outcome,
)

data class Word(
    /** Unix time of creation, and the only key. */
    val id: Long,
    val entry: Entry,
    val created: Moment,
    /** Unix time of the last change. */
    val modified: Long,
    /** All answers, sorted by time. */
    val log: List<Answer> = emptyList(),
)

sealed class VocabException(message: String? = null, cause: Throwable? = null) :
    Exception(message, cause) {
    /** [code] is the primary SQLite result code. */
    class Sqlite(val code: Int, cause: Throwable) : VocabException(cause.message, cause)

    class Io(cause: java.io.IOException) : VocabException(cause.message, cause)

    class NotOurs : VocabException("not an Easy Vocabulary Book database")

    class TooNew(val version: Long) :
        VocabException("database version $version is newer than this program")

    class OtherLanguage : VocabException("the books have different languages")

    class Cancelled : VocabException("cancelled")

    class NotFound : VocabException("not found")

    class BadWord(val id: Long) : VocabException("word $id has invalid data")

    class FileExists : VocabException("the file already exists")

    class SameFile : VocabException("the source and the destination are the same file")

    class FileName(val error: NameError) : VocabException("invalid file name: $error")
}

/** Lets the UI thread tell background work to stop. */
class Cancel {
    @Volatile
    var isCancelled = false
        private set

    fun cancel() {
        isCancelled = true
    }

    fun check() {
        if (isCancelled) throw VocabException.Cancelled()
    }
}
