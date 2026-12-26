// Suggests the forms of Japanese words, see section 7.5 of `doc/easyvocabook/rust-spec.md`.
//
// The rules are in `rust/apps/easyvocabook/data/ja-conjugation.txt`, shared with the desktop
// version. What is not certain is left out.
package tw.idv.woofdog.easyvocabook.vocab

private val VERB = listOf("masu_form", "te_form", "nai_form")
private val ADJECTIVE = listOf("te_form", "negative", "past")

/** Each line split into fields; the first one is the kind. */
private val RULES: List<List<String>> by lazy {
    val text =
        Suggestion::class.java.getResourceAsStream("/ja-conjugation.txt")!!.use {
            it.readBytes().toString(Charsets.UTF_8)
        }
    text.lines().map { line -> line.split(Regex("\\s+")).filter { it.isNotEmpty() } }
}

data class Suggestion(
    val label: String,
    val value: String,
    /** Empty if the word has no reading. */
    val reading: String,
)

/** Empty when the word does not fit its class and group, or when there are no rules for it. */
fun suggest(entry: Entry): List<Suggestion> {
    val word = entry.word.trim()
    val reading = entry.reading.trim()
    val forms = { text: String -> conjugate(text, word, entry.cls, entry.group) }
    val readings = forms(reading).toMap()
    // The reading shows what kanji hide, so the group must be wrong.
    if (reading.isNotEmpty() && readings.isEmpty()) return emptyList()
    return forms(word).map { (label, value) -> Suggestion(label, value, readings[label] ?: "") }
}

/** The lines of one kind, without the kind. */
private fun rules(kind: String): List<List<String>> =
    RULES.filter { it.firstOrNull() == kind }.map { it.drop(1) }

private fun matches(word: String, patterns: List<String>): Boolean = patterns.any { p ->
    val (how, text) = p.split(':', limit = 2).let { it[0] to it.getOrElse(1) { "" } }
    when (how) {
        "is" -> word == text
        "end" -> word.endsWith(text)
        else -> false
    }
}

/** [text] is the word or its reading. Only the word tells whether it is an exception. */
private fun conjugate(
    text: String,
    word: String,
    cls: String,
    group: VerbGroup?,
): List<Pair<String, String>> =
    when {
        text.isEmpty() -> emptyList()
        cls == "verb" && group == VerbGroup.GODAN -> godan(text, word)
        cls == "verb" && group == VerbGroup.ICHIDAN -> ichidan(text)
        cls == "verb" && group == VerbGroup.IRREGULAR -> irregular(text, word)
        cls == "i-adj" -> iAdjective(text, word)
        cls == "na-adj" -> rules("na-adj").flatMap { join(ADJECTIVE, text, it) }
        else -> emptyList()
    }

private fun join(labels: List<String>, stem: String, endings: List<String>) =
    labels.zip(endings).map { (l, e) -> l to stem + e }

private fun String.stripSuffix(suffix: String): String? =
    if (endsWith(suffix)) dropLast(suffix.length) else null

private fun godan(text: String, word: String): List<Pair<String, String>> {
    val (stem, endings) =
        rules("godan").firstNotNullOfOrNull { r -> text.stripSuffix(r[0])?.let { it to r.drop(1) } }
            ?: return emptyList()
    val forms = join(VERB, stem, endings).toMutableList()
    for ((kind, base) in listOf("except" to stem, "whole" to "")) {
        for (rule in rules(kind).filter { matches(word, it.drop(2)) }) {
            for (i in forms.indices) {
                if (forms[i].first == rule[0]) forms[i] = rule[0] to base + rule[1]
            }
        }
    }
    return forms
}

private fun isHiragana(c: Char) = c in '\u3041'..'\u3096'

private fun ichidan(text: String): List<Pair<String, String>> {
    val allowed = rules("ichidan-before").flatten().joinToString("")
    val fits = { stem: String ->
        val last = stem.lastOrNull()
        last != null && (!isHiragana(last) || last in allowed)
    }
    return rules("ichidan").firstNotNullOfOrNull { r ->
        text.stripSuffix(r[0])?.takeIf(fits)?.let { join(VERB, it, r.drop(1)) }
    } ?: emptyList()
}

private fun irregular(text: String, word: String): List<Pair<String, String>> {
    val isKanji = { s: String ->
        s.codePointCount(0, s.length) == 1 && s.codePointAt(0) in 0x4e00..0x9fff
    }
    val isUnsure = rules("unsure").any { r -> word.stripSuffix(r[0])?.let(isKanji) == true }
    val forms =
        rules("irregular").firstNotNullOfOrNull { r ->
            text.stripSuffix(r[0])?.let { join(VERB, it, r.drop(1)) }
        } ?: emptyList()
    return forms.filter { !(isUnsure && it.first == "nai_form") }
}

private fun iAdjective(text: String, word: String): List<Pair<String, String>> {
    val good =
        rules("good").firstNotNullOfOrNull { r ->
            text.stripSuffix(r[0])?.takeIf { matches(word, r.drop(2)) }?.let { it + r[1] }
        } ?: text
    return rules("i-adj").firstNotNullOfOrNull { r ->
        good.stripSuffix(r[0])?.let { join(ADJECTIVE, it, r.drop(1)) }
    } ?: emptyList()
}
