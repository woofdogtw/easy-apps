// The statistics of a list of words, see chapter 9 of `doc/easyvocabook/rust-spec.md`.
package tw.idv.woofdog.easyvocabook.vocab

/** How many of the weakest words are listed. */
private const val WEAKEST = 10

data class Summary(
    val words: Int = 0,
    val practiced: Int = 0,
    val due: Int = 0,
    private val total: Double = 0.0,
) {
    internal fun add(word: Word, today: Date): Summary {
        val skill = skill(word.log) ?: return copy(words = words + 1)
        val days = nextIn(word.log, today)
        return Summary(
            words + 1,
            practiced + 1,
            due + if (days != null && days <= 0) 1 else 0,
            total + skill,
        )
    }

    /** The mean of the words that have been practiced. */
    fun skill(): Double? = if (practiced > 0) total / practiced else null
}

/** All words together, and each class. */
fun summarize(
    words: Iterable<Word>,
    language: Language,
    today: Date,
): Pair<Summary, List<Pair<WordClass, Summary>>> {
    var all = Summary()
    val classes = LinkedHashMap<WordClass, Summary>()
    for (word in words) {
        all = all.add(word, today)
        val cls = WordClass.of(word, language)
        classes[cls] = (classes[cls] ?: Summary()).add(word, today)
    }
    val sorted = classes.toList().sortedBy { it.first.order(language) }
    return all to sorted
}

/** Those that are not known yet, the weakest first. */
fun weakest(words: Iterable<Word>): List<Pair<Word, Double>> =
    words
        .mapNotNull { w -> skill(w.log)?.let { w to it } }
        .filter { (_, skill) -> skill + 1e-9 < KNOWN }
        .sortedWith(
            compareBy<Pair<Word, Double>> { it.second }
                .thenByDescending { questions(it.first) }
                .thenBy { it.first.id },
        )
        .take(WEAKEST)

/** How often the word has been asked. */
fun questions(word: Word): Int =
    word.log.indices.count { it == 0 || word.log[it].time != word.log[it - 1].time }
