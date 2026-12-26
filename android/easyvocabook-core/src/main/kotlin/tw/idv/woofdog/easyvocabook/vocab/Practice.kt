// The rules of the practice, see chapter 3 of `doc/easyvocabook/rust-spec.md`.
//
// This file can be replaced without changing anything else. It only gets the answers of the past,
// the words asked in this round and the current day, so every device gets the same result. Nothing
// of what it computes is stored.
package tw.idv.woofdog.easyvocabook.vocab

import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow

/** Each day counts this much of the following one. */
private const val FADE = 0.85

/** Lowers the skill as long as there are only a few answers. */
private const val DOUBT = 0.5

/** From this skill on, a word counts as known. */
const val KNOWN = 0.65

/** With this many weak words, new ones have to wait until everything due has been asked. */
private const val LEARNING = 20

/** Of weak, known and new words. */
private val SHARES = doubleArrayOf(5.0, 3.0, 2.0)

/** The days until the next review, by skill. */
private val GAPS = listOf(0.90 to 45L, 0.85 to 21L, 0.75 to 7L, KNOWN to 3L, 0.0 to 1L)

/** Random numbers from 0 up to, but not including, 1. */
typealias Random = () -> Double

/** From 0 to 1. `null` without any answer. The answers must be sorted by time. */
fun skill(log: List<Answer>): Double? {
    if (log.isEmpty()) return null
    var sum = 0.0
    var weights = 0.0
    var weight = 1.0
    var i = log.size - 1
    // The newest day first: the mean of its questions, each of which is the mean of its items.
    while (i >= 0) {
        val day = log[i].time.date
        var score = 0.0
        var questions = 0.0
        while (i >= 0 && log[i].time.date == day) {
            val time = log[i].time
            var right = 0.0
            var items = 0.0
            while (i >= 0 && log[i].time == time) {
                if (log[i].outcome == Outcome.RIGHT) right += 1
                items += 1
                i--
            }
            score += right / items
            questions += 1
        }
        sum += weight * score / questions
        weights += weight
        weight *= FADE
    }
    return sum / (weights + DOUBT)
}

private fun gap(skill: Double): Long =
    // The skill may be a tiny bit too small because of rounding.
    GAPS.firstOrNull { (from, _) -> skill + 1e-9 >= from }?.second ?: 1

/**
 * How many days are left until the next review; 0 or less means today. `null` without any answer.
 */
fun nextIn(log: List<Answer>, today: Date): Long? {
    val last = log.lastOrNull()?.time?.date?.number() ?: return null
    return last + gap(skill(log) ?: return null) - today.number()
}

/** The words asked since the practice was opened, answered or not. */
class Round {
    private val asked = ArrayList<Long>()

    val ids: List<Long>
        get() = asked

    fun note(id: Long) {
        asked.add(id)
    }
}

enum class Reason {
    /** Due, but not known well. */
    WEAK,

    /** Due and known. */
    REVIEW,
    NEW,

    /** Nothing is due, and there are no new words. */
    AHEAD,
}

data class Pick(val id: Long, val reason: Reason)

private class Candidate(
    val id: Long,
    /** `null` if it is new. */
    val skill: Double?,
    /** The part of the gap that has passed. It is due from 1 on. */
    val due: Double,
)

/** Selects the next word out of the numbers and answers of the words in question. */
fun pickWord(
    scope: List<Pair<Long, List<Answer>>>,
    round: Round,
    today: Date,
    random: Random,
): Pick? {
    var skip = round.ids.toHashSet()
    if (scope.all { it.first in skip }) {
        // Start again, but not with those that have just been asked.
        skip = round.ids.asReversed().take(scope.size / 2).toHashSet()
    }
    var weak = 0
    val groups = List(3) { ArrayList<Candidate>() }
    val ahead = ArrayList<Candidate>()
    for ((id, log) in scope) {
        val skill = skill(log)
        val isKnown = skill != null && skill + 1e-9 >= KNOWN
        if (skill != null && !isKnown) weak++
        if (id in skip) continue
        val last = log.lastOrNull()
        val due =
            if (skill != null && last != null) {
                val days = today.number() - last.time.date.number()
                days.toDouble() / gap(skill)
            } else 0.0
        val candidate = Candidate(id, skill, due)
        when {
            skill == null -> groups[2].add(candidate)
            due < 1.0 -> ahead.add(candidate)
            else -> groups[if (isKnown) 1 else 0].add(candidate)
        }
    }
    if (weak >= LEARNING && !(groups[0].isEmpty() && groups[1].isEmpty())) groups[2].clear()
    val missing = { c: Candidate -> 1.0 - (c.skill ?: 0.0) }
    val (word, reason) =
        if (groups.all { it.isEmpty() }) {
            // The closest to its review. If all have been asked today, the weakest.
            val weight = { c: Candidate -> max(c.due, 0.0).pow(4) + 1e-3 * (0.05 + missing(c)) }
            (draw(ahead, weight, random) ?: return null) to Reason.AHEAD
        } else {
            val share = { i: Int -> if (groups[i].isEmpty()) 0.0 else SHARES[i] }
            val i = draw(listOf(0, 1, 2), share, random) ?: return null
            val weight = { c: Candidate ->
                if (c.skill != null) missing(c) + min(c.due, 3.0) else 1.0
            }
            val reason = listOf(Reason.WEAK, Reason.REVIEW, Reason.NEW)[i]
            (draw(groups[i], weight, random) ?: return null) to reason
        }
    return Pick(word.id, reason)
}

/**
 * Selects what to ask in addition to the word. The less an item is known, the more likely it is.
 */
fun pickItem(items: List<String>, log: List<Answer>, random: Random): String? {
    val weight = { item: String ->
        val s = skill(log.filter { it.item == item })
        1.0 + 2.0 * (1.0 - (s ?: 0.0))
    }
    return draw(items, weight, random)
}

/** Selects one by chance, in proportion to the weights. */
private fun <T> draw(list: List<T>, weight: (T) -> Double, random: Random): T? {
    var rest = random() * list.sumOf(weight)
    for (item in list) {
        rest -= weight(item)
        if (rest < 0.0) return item
    }
    // Only because of rounding.
    return list.lastOrNull { weight(it) > 0.0 }
}
