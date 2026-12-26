// Sorting, grouping, filtering and searching, see section 7 of `doc/easyvocabook/rust-spec.md`.
package tw.idv.woofdog.easyvocabook.vocab

import java.text.Normalizer
import tw.idv.woofdog.easyvocabook.vocab.KNOWN as KNOWN_SKILL

/** From this skill on, a word counts as known very well. */
private const val FIRM_SKILL = 0.85

/** How many tags are suggested. */
private const val SUGGESTIONS = 6

enum class SortBy {
    WORD,
    CLASS,
    SKILL,
    CREATED,
}

/** Verbs with a type are separate classes. They come first. */
sealed interface WordClass {
    data class Verb(val transitivity: Transitivity) : WordClass

    /** A key of [Language.classes], or empty. */
    data class Other(val cls: String) : WordClass

    fun order(language: Language): Int =
        when (this) {
            is Verb -> transitivity.ordinal
            is Other -> {
                val classes = language.classes
                val position = classes.indexOf(cls).takeIf { it >= 0 } ?: classes.size
                Transitivity.entries.size + position
            }
        }

    companion object {
        fun of(word: Word, language: Language): WordClass {
            val cls = word.entry.cls
            val kind = word.entry.transitivity?.takeIf { language.hasVerbTypes(cls) }
            return if (kind != null) Verb(kind) else Other(cls)
        }
    }
}

enum class Band {
    NEW,
    WEAK,
    KNOWN,
    FIRM;

    companion object {
        internal fun of(skill: Double?): Band =
            when {
                skill == null -> NEW
                skill + 1e-9 < KNOWN_SKILL -> WEAK
                skill + 1e-9 < FIRM_SKILL -> KNOWN
                else -> FIRM
            }
    }
}

sealed interface Group {
    /** One letter, or `null` for what is not a letter. */
    data class Initial(val letter: String?) : Group

    data class OfClass(val cls: WordClass) : Group

    data class OfBand(val band: Band) : Group

    /** `YYYYMM` */
    data class Month(val month: Int) : Group
}

private class Key(
    val word: Word,
    val group: Group,
    val order1: Int,
    val order2: Long,
    val order3: Double,
    val sound: Pair<String, String>,
)

/** Sorts the words, and puts them into groups that are never empty. */
fun arrange(
    words: Iterable<Word>,
    language: Language,
    by: SortBy,
    descending: Boolean,
): List<Pair<Group, List<Word>>> {
    val keys = words.map { word ->
        val sound = sound(word, language)
        when (by) {
            SortBy.WORD -> {
                val initial = initial(sound.first, language)
                val order = initial?.codePointAt(0) ?: Int.MAX_VALUE
                Key(word, Group.Initial(initial), order, 0, 0.0, sound)
            }
            SortBy.CLASS -> {
                val cls = WordClass.of(word, language)
                Key(word, Group.OfClass(cls), cls.order(language), 0, 0.0, sound)
            }
            SortBy.SKILL -> {
                val skill = skill(word.log)
                val band = Band.of(skill)
                Key(word, Group.OfBand(band), band.ordinal, 0, skill ?: 0.0, sound)
            }
            SortBy.CREATED -> {
                val month = word.created.date.yearMonth
                Key(word, Group.Month(month), 0, word.created.value, 0.0, sound)
            }
        }
    }
    fun turn(order: Int, turned: Boolean) = if (turned) -order else order
    val sorted = keys.sortedWith { a, b ->
        var order = a.order1.compareTo(b.order1)
        if (order == 0) order = a.order2.compareTo(b.order2)
        if (order == 0) order = a.order3.compareTo(b.order3)
        var sound = byCodePoints(a.sound.first, b.sound.first)
        if (sound == 0) sound = byCodePoints(a.sound.second, b.sound.second)
        // Within the same group, words stay in alphabetic order.
        turn(order, descending).takeIf { it != 0 }
            ?: turn(sound, descending && by == SortBy.WORD).takeIf { it != 0 }
            ?: a.word.id.compareTo(b.word.id)
    }
    val groups = ArrayList<Pair<Group, MutableList<Word>>>()
    for (key in sorted) {
        val last = groups.lastOrNull()
        if (last != null && last.first == key.group) last.second.add(key.word)
        else groups.add(key.group to mutableListOf(key.word))
    }
    return groups
}

/** Like the order of Rust strings, which differs from UTF-16 above U+FFFF. */
private fun byCodePoints(a: String, b: String): Int {
    val x = a.codePoints().toArray()
    val y = b.codePoints().toArray()
    for (i in 0 until minOf(x.size, y.size)) {
        if (x[i] != y[i]) return x[i].compareTo(y[i])
    }
    return x.size.compareTo(y.size)
}

private fun codePoints(text: String): Sequence<Int> = text.codePoints().iterator().asSequence()

private fun fromCodePoints(codes: Sequence<Int>): String =
    StringBuilder().apply { codes.forEach { appendCodePoint(it) } }.toString()

private fun nfd(text: String) = Normalizer.normalize(text, Normalizer.Form.NFD)

/** What decides the order: first without marks, and then with them. */
private fun sound(word: Word, language: Language): Pair<String, String> {
    val entry = word.entry
    if (language != Language.JAPANESE) return plain(entry.word) to entry.word.lowercase()
    val text = hiragana(entry.reading.ifEmpty { entry.word }.lowercase())
    // Marks turn "ka" into "ga", and small letters are right before the normal ones.
    val small =
        setOf(0x3041, 0x3043, 0x3045, 0x3047, 0x3049, 0x3063, 0x3083, 0x3085, 0x3087, 0x308e)
    val codes =
        codePoints(nfd(text))
            .filter { it != 0x3099 && it != 0x309a }
            .map { if (it in small) it + 1 else it }
    return fromCodePoints(codes) to text
}

private fun isCombiningMark(code: Int): Boolean =
    when (Character.getType(code).toByte()) {
        Character.NON_SPACING_MARK,
        Character.COMBINING_SPACING_MARK,
        Character.ENCLOSING_MARK -> true
        else -> false
    }

/** Without accents. Hangul is split into letters, which keeps the order. */
private fun plain(text: String): String =
    fromCodePoints(codePoints(nfd(text)).filter { !isCombiningMark(it) }).lowercase()

/** The first kana of each row of the table. */
private val ROWS =
    intArrayOf(0x3042, 0x304b, 0x3055, 0x305f, 0x306a, 0x306f, 0x307e, 0x3084, 0x3089, 0x308f)

/** The letters for the first consonants of Hangul syllables, from U+1100 on. */
private val CONSONANTS =
    intArrayOf(
        0x31,
        0x32,
        0x34,
        0x37,
        0x38,
        0x39,
        0x41,
        0x42,
        0x43,
        0x45,
        0x46,
        0x47,
        0x48,
        0x49,
        0x4a,
        0x4b,
        0x4c,
        0x4d,
        0x4e,
    )

private fun initial(sound: String, language: Language): String? {
    if (sound.isEmpty()) return null
    val first = sound.codePointAt(0)
    val letter =
        when (language) {
            Language.JAPANESE -> {
                val isKana = first in 0x3041..0x3093
                ROWS.lastOrNull { isKana && it <= first }
            }
            Language.ENGLISH -> {
                val upper = if (first in 'a'.code..'z'.code) first - 32 else first
                upper.takeIf { it in 'A'.code..'Z'.code }
            }
            Language.OTHER -> {
                val low = CONSONANTS.getOrNull(first - 0x1100)
                when {
                    low != null -> 0x3100 + low
                    Character.isAlphabetic(first) -> {
                        val upper = String(Character.toChars(first)).uppercase()
                        return String(Character.toChars(upper.codePointAt(0)))
                    }
                    else -> null
                }
            }
        }
    return letter?.let { String(Character.toChars(it)) }
}

/** Katakana as hiragana. */
private fun hiragana(text: String): String =
    fromCodePoints(codePoints(text).map { if (it in 0x30a1..0x30f6) it - 0x60 else it })

/** For finding text: neither case nor the kind of kana matters. */
private fun fold(text: String): String = hiragana(text.trim().lowercase())

/** A text to look for. */
class Needle(text: String) {
    private val text = fold(text)

    val isEmpty
        get() = text.isEmpty()

    private fun isIn(texts: Iterable<String>): Boolean = texts.any { fold(it).contains(text) }

    /** Compares it with the word, its reading and its forms. */
    internal fun isInWord(word: Word): Boolean {
        val e = word.entry
        return isIn(listOf(e.word, e.reading)) ||
            isIn(e.forms.map { it.value }) ||
            isIn(e.forms.map { it.reading })
    }

    internal fun isInContent(word: Word): Boolean {
        val e = word.entry
        return isIn(e.meanings) ||
            isIn(listOf(e.note)) ||
            isIn(e.sentences.flatMap { listOf(it.text, it.translation) })
    }

    internal fun isInTag(tag: String) = isIn(listOf(tag))

    /** The quick filter above the list. */
    fun matches(word: Word): Boolean =
        isEmpty || isInWord(word) || isIn(word.entry.meanings + word.entry.tags)

    override fun equals(other: Any?) = other is Needle && other.text == text

    override fun hashCode() = text.hashCode()
}

enum class Condition {
    NEW,
    WEAK,
    DUE,
}

/** Conditions that are `null` are not checked. */
data class Search(
    /** One condition is enough. */
    val any: Boolean = false,
    /** In the word, its reading or its forms. */
    val word: Needle? = null,
    /** In the meanings, the sentences or the note. */
    val content: Needle? = null,
    /** One of these. */
    val classes: List<String>? = null,
    /** One of these. */
    val tags: List<String>? = null,
    val condition: Condition? = null,
    /** Both days are included. */
    val created: Pair<Date, Date>? = null,
) {
    fun matches(word: Word, today: Date): Boolean {
        val entry = word.entry
        val created = word.created.date
        val condition = { c: Condition ->
            when (c) {
                Condition.NEW -> word.log.isEmpty()
                Condition.WEAK -> Band.of(skill(word.log)) == Band.WEAK
                Condition.DUE -> nextIn(word.log, today)?.let { it <= 0 } ?: false
            }
        }
        val results =
            listOfNotNull(
                this.word?.isInWord(word),
                content?.isInContent(word),
                classes?.contains(entry.cls),
                tags?.let { t -> entry.tags.any { it in t } },
                this.condition?.let(condition),
                this.created?.let { (from, to) -> created in from..to },
            )
        return if (any) results.any { it } else results.all { it }
    }
}

/** All tags, with 2 before 10. */
fun tags(words: Iterable<Word>): List<String> =
    words.flatMap { it.entry.tags }.sortedWith(::natural).distinct()

/** Tags that the user probably wants to add, with the last used ones first. */
fun suggestTags(words: List<Word>, given: List<String>, typed: String): List<String> {
    val needle = Needle(typed)
    val used = HashMap<String, Pair<Moment, Long>>()
    val later = compareBy<Pair<Moment, Long>>({ it.first }, { it.second })
    for (word in words) {
        for (tag in word.entry.tags) {
            val mine = word.created to word.id
            val last = used[tag]
            if (last == null || later.compare(mine, last) > 0) used[tag] = mine
        }
    }
    return used.entries
        .filter { (tag, _) -> tag !in given && needle.isInTag(tag) }
        .sortedWith { a, b ->
            later.compare(b.value, a.value).takeIf { it != 0 } ?: natural(a.key, b.key)
        }
        .map { it.key }
        .take(SUGGESTIONS)
}

/** Several tags may be entered at once. */
fun splitTags(text: String): List<String> = distinct(text.split(',', '\uff0c', '\u3001'))

/** Compares numbers by their value. */
internal fun natural(a: String, b: String): Int {
    val x = a.lowercase().codePoints().toArray()
    val y = b.lowercase().codePoints().toArray()
    fun isDigit(c: Int) = c in '0'.code..'9'.code
    fun number(codes: IntArray, start: Int): Pair<String, Int> {
        var end = start
        while (end < codes.size && isDigit(codes[end])) end++
        val digits = String(codes, start, end - start).trimStart('0')
        return digits to end
    }
    var i = 0
    var j = 0
    while (true) {
        val c = x.getOrNull(i)
        val d = y.getOrNull(j)
        val order =
            when {
                c == null && d == null -> return byCodePoints(a, b)
                c != null && d != null && isDigit(c) && isDigit(d) -> {
                    val (m, ni) = number(x, i)
                    val (n, nj) = number(y, j)
                    i = ni
                    j = nj
                    m.length.compareTo(n.length).takeIf { it != 0 } ?: m.compareTo(n)
                }
                else -> {
                    i++
                    j++
                    // Nothing comes before anything.
                    when {
                        c == null -> -1
                        d == null -> 1
                        else -> c.compareTo(d)
                    }
                }
            }
        if (order != 0) return order
    }
}
