// What the languages offer: parts of speech and word forms. The keys are those of the database,
// and of the texts.
package tw.idv.woofdog.easyvocabook.vocab

/** The verb with the same meaning but the other transitivity. It is stored like a form. */
const val PAIR = "transitive_pair"

/** The language of a whole book. */
enum class Language(val key: String) {
    ENGLISH("en"),
    JAPANESE("ja"),
    OTHER("other");

    /** The parts of speech, in the order of the list. */
    val classes: List<String>
        get() =
            when (this) {
                ENGLISH ->
                    listOf(
                        "noun",
                        "verb",
                        "adjective",
                        "adverb",
                        "pronoun",
                        "preposition",
                        "conjunction",
                        "interjection",
                        "other",
                    )
                JAPANESE ->
                    listOf(
                        "noun",
                        "verb",
                        "i-adj",
                        "na-adj",
                        "adverb",
                        "particle",
                        "aux-verb",
                        "conjunction",
                        "other",
                    )
                OTHER -> listOf("noun", "verb", "adjective", "adverb", "other")
            }

    /** The forms that a part of speech has. The form of the word itself is not listed. */
    fun forms(cls: String): List<String> =
        when {
            this == ENGLISH && cls == "verb" -> listOf("past_tense", "past_participle", "gerund")
            this == ENGLISH && cls == "noun" -> listOf("plural")
            this == ENGLISH && cls == "adjective" -> listOf("comparative", "superlative")
            this == JAPANESE && cls == "verb" -> listOf("masu_form", "te_form", "nai_form", PAIR)
            this == JAPANESE && cls == "i-adj" -> listOf("te_form", "negative", "past")
            this == JAPANESE && cls == "na-adj" -> listOf("te_form", "negative")
            else -> emptyList()
        }

    /** The form that is worth a column in the list. */
    fun companion(cls: String): String? =
        when {
            this == ENGLISH && cls == "verb" -> "past_tense"
            this == ENGLISH && cls == "noun" -> "plural"
            this == ENGLISH && cls == "adjective" -> "comparative"
            this == JAPANESE && cls == "verb" -> PAIR
            this == JAPANESE && (cls == "i-adj" || cls == "na-adj") -> "negative"
            else -> null
        }

    /** Whether words of this class are transitive or not, and belong to a verb group. */
    fun hasVerbTypes(cls: String): Boolean = this == JAPANESE && cls == "verb"

    companion object {
        fun fromKey(key: String): Language? = entries.firstOrNull { it.key == key }
    }
}

enum class Transitivity(val key: String) {
    INTRANSITIVE("intransitive"),
    TRANSITIVE("transitive"),
    BOTH("ambitransitive");

    /** What the other verb of a pair is. */
    val opposite: Transitivity?
        get() =
            when (this) {
                INTRANSITIVE -> TRANSITIVE
                TRANSITIVE -> INTRANSITIVE
                BOTH -> null
            }

    companion object {
        fun fromKey(key: String): Transitivity? = entries.firstOrNull { it.key == key }
    }
}

enum class VerbGroup(val key: String) {
    GODAN("godan"),
    ICHIDAN("ichidan"),
    IRREGULAR("irregular");

    companion object {
        fun fromKey(key: String): VerbGroup? = entries.firstOrNull { it.key == key }
    }
}
