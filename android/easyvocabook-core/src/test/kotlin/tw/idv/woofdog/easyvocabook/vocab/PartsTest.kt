// Ported from the tests in rust/apps/easyvocabook/src/vocab: date.rs, practice.rs and merge.rs.
package tw.idv.woofdog.easyvocabook.vocab

import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private fun answer(time: Long, item: String, right: Boolean) =
    Answer(Moment(time), item, if (right) Outcome.RIGHT else Outcome.WRONG)

/** One answer a day from 2027-01-01 on; `1` is right. */
private fun days(results: String): List<Answer> = results.mapIndexed { i, c ->
    answer((20_270_101L + i) * 1_000_000, "word", c == '1')
}

private fun stamp(lastModify: Long, wordsModify: Long, count: Long? = 1) =
    Stamp(1, Language.JAPANESE, lastModify, wordsModify, count)

class PartsTest {
    // Dates

    @Test
    fun countsDays() {
        fun days(a: Int, b: Int) = Date(b).number() - Date(a).number()
        assertEquals(0L, days(20261221, 20261221))
        assertEquals(1L, days(20261231, 20270101))
        assertEquals(2L, days(20280228, 20280301))
        assertEquals(1L, days(20270228, 20270301))
        assertEquals(3L, days(20270228, 20270231))
    }

    @Test
    fun secondsCarryOver() {
        fun next(n: Long) = Moment(n).nextSecond().value
        assertEquals(20_261_221_080_059, next(20_261_221_080_058))
        assertEquals(20_261_221_090_000, next(20_261_221_085_959))
        assertEquals(20_270_101_000_000, next(20_261_231_235_959))
        assertNull(Moment.fromDb(0))
        assertNull(Moment.fromDb(Long.MAX_VALUE))
    }

    // Practice

    @Test
    fun examplesOfTheSpecification() {
        for ((results, percent, daysLeft) in
            listOf(
                Triple("1", 67, 3L),
                Triple("11", 79, 7L),
                Triple("1111", 86, 21L),
                Triple("1111111", 90, 45L),
                Triple("0", 0, 1L),
                Triple("011", 60, 1L),
                Triple("0111", 70, 3L),
                Triple("1110", 59, 1L),
            )) {
            val log = days(results)
            assertEquals(results, percent, (skill(log)!! * 100).roundToInt())
            val last = log.last().time.date
            assertEquals(results, daysLeft, nextIn(log, last))
            assertEquals(daysLeft - 2, nextIn(log, Date(last.value + 2)))
        }
        assertNull(skill(emptyList()))
        assertNull(nextIn(emptyList(), Date(20270101)))
    }

    @Test
    fun aDayCountsOnceAndAQuestionByItsItems() {
        val day = 20_270_101_000_000
        val half = listOf(answer(day, "word", true), answer(day, "te_form", false))
        assertEquals(0.5 / 1.5, skill(half)!!, 1e-9)
        // The second question is right, so the day is 0.75.
        val two = half + answer(day + 1, "word", true)
        assertEquals(0.75 / 1.5, skill(two)!!, 1e-9)
        val many = (0L until 50).map { answer(day + it, "word", true) }
        assertEquals(skill(many.take(1)), skill(many))
        val gaveUp = listOf(many[0].copy(outcome = Outcome.GAVE_UP))
        assertEquals(0.0, skill(gaveUp))
    }

    private fun pick(words: List<Pair<Long, List<Answer>>>, round: Round, today: Int, seed: Long) =
        pickWord(words, round, Date(today), random(seed))!!

    @Test
    fun asksEveryWordOnceBeforeStartingAgain() {
        val words = (0L until 9).map { it to days(listOf("", "0", "11")[(it % 3).toInt()]) }
        val round = Round()
        val ids = ArrayList<Long>()
        for (i in 0L until 18) {
            val id = pick(words, round, 20270104, i + 7).id
            round.note(id)
            ids.add(id)
        }
        assertEquals(9, ids.take(9).toSet().size)
        // Not one of the 4 asked last.
        for (i in 9 until 18) assertTrue("$ids", ids[i] !in ids.subList(i - 4, i))
        assertNull(pickWord(emptyList(), round, Date(20270104), random(1)))
        round.note(5)
        assertEquals(5L, pick(listOf(5L to days("1")), round, 20270101, 1).id)
    }

    @Test
    fun dueWordsComeFirstWhenManyAreWeak() {
        fun reasons(weak: Long, today: Int): List<Int> {
            val words =
                (0 until weak).map { it to days("0") } +
                    (100L until 150).map { it to days("1") } +
                    (200L until 250).map { it to emptyList<Answer>() }
            val counts = IntArray(4)
            for (seed in 1L..1000) counts[pick(words, Round(), today, seed * 7919).reason.ordinal]++
            return counts.toList()
        }
        // Everything is due: 5 to 3 to 2.
        val (weak, review, new, ahead) = reasons(19, 20270110)
        assertTrue("$weak $review", weak in 440 until 560 && review in 250 until 350)
        assertTrue("$new $ahead", new in 150 until 250 && ahead == 0)
        val counts = reasons(20, 20270110)
        assertEquals(0 to 0, counts[2] to counts[3])
        // Nothing is due on the same day, so there is time for new words.
        assertEquals(listOf(0, 0, 1000, 0), reasons(30, 20270101))
    }

    @Test
    fun reviewsAheadWhatIsClosest() {
        // Due after 3 days and after 7 days; 2 days have passed.
        val words = listOf(1L to days("1"), 2L to days("11"))
        val ones =
            (1L..300).count { s ->
                val pick = pick(words, Round(), 20270103, s * 7919)
                assertEquals(Reason.AHEAD, pick.reason)
                pick.id == 1L
            }
        assertTrue(ones > 270)
    }

    @Test
    fun prefersItemsThatAreNotKnown() {
        val day = 20_270_101_000_000
        val log = listOf(answer(day, "masu_form", true), answer(day + 1, "te_form", false))
        val counts = IntArray(3)
        val items = listOf("masu_form", "te_form", "nai_form")
        val random = random(99)
        repeat(3000) { counts[items.indexOf(pickItem(items, log, random))]++ }
        // The weights are 5/3, 3 and 3.
        assertTrue(counts.toList().toString(), counts[0] in 560 until 740)
        assertNull(pickItem(emptyList(), log, random))
    }

    // Merging

    /** The rows of the table in section 10.1. */
    @Test
    fun decidesWhichWordsToKeep() {
        val empty = stamp(0, 0, 0)
        for (synced in listOf(null, 5L, 9L)) {
            assertEquals(Decision.Nothing, decide(stamp(9, 5), stamp(9, 5), synced))
            assertEquals(Decision.Practice, decide(stamp(8, 5), stamp(9, 5), synced))
            assertEquals(Decision.Words(Side.REMOTE), decide(empty, stamp(9, 5), synced))
            assertEquals(Decision.Words(Side.LOCAL), decide(stamp(9, 5), empty, synced))
        }
        // Practice on the other side does not matter.
        assertEquals(Decision.Words(Side.LOCAL), decide(stamp(7, 7), stamp(9, 5), 5))
        assertEquals(Decision.Words(Side.REMOTE), decide(stamp(9, 5), stamp(7, 7), 5))
        // Somebody has put an older file on the server.
        assertEquals(Decision.Words(Side.REMOTE), decide(stamp(5, 5), stamp(3, 3), 5))
        assertEquals(Decision.AskRestored, decide(stamp(3, 3), stamp(5, 5), 5))
        val emptied = stamp(9, 9, 0)
        assertEquals(Decision.AskRestored, decide(emptied, stamp(5, 5), 5))
        assertEquals(Decision.AskNewer, decide(stamp(7, 7), stamp(6, 6), 5))
        assertEquals(Decision.AskNewer, decide(stamp(6, 6), stamp(7, 7), null))
        // Not blank: the words have been deleted.
        assertEquals(Decision.AskNewer, decide(emptied, stamp(7, 7), null))
    }
}
