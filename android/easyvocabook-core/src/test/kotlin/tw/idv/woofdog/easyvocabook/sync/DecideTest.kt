// Ported from the tests in rust/apps/easyvocabook/src/sync/decide.rs.
package tw.idv.woofdog.easyvocabook.sync

import org.junit.Assert.assertEquals
import org.junit.Test
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.Stamp

private fun stamp(lastModify: Long) = Stamp(1, Language.ENGLISH, lastModify, lastModify, 1)

private val BLANK = stamp(0).copy(count = 0)

private fun synced(time: Long) = Synced(time, time)

class DecideTest {
    @Test
    fun mergesWhenThereIsSomethingNew() {
        assertEquals(Action.Create, decide(stamp(5), null, null, 1))
        assertEquals(Action.Missing, decide(BLANK, null, synced(5), 1))
        assertEquals(Action.Nothing, decide(stamp(5), stamp(5), null, 1))
        assertEquals(Action.Merge(Side.REMOTE), decide(BLANK, stamp(5), null, 1))
        val new = stamp(7)
        val old = stamp(5)
        assertEquals(Action.Merge(Side.LOCAL), decide(new, old, synced(5), 1))
        assertEquals(Action.Merge(Side.REMOTE), decide(old, new, synced(5), 1))
        // Only practice is new.
        val practiced = old.copy(lastModify = 9)
        assertEquals(Action.Merge(Side.LOCAL), decide(old, practiced, null, 1))
        assertEquals(Action.Ask(Question.Conflict(new, old)), decide(new, old, null, 1))
        assertEquals(Action.Ask(Question.Restored(old, new)), decide(old, new, synced(7), 1))
    }

    @Test
    fun neverMixesLanguages() {
        val other = stamp(7).copy(language = Language.JAPANESE)
        for (local in listOf(stamp(5), stamp(7), BLANK)) {
            assertEquals(Action.OtherLanguage, decide(local, other, synced(5), 1))
        }
    }

    @Test
    fun asksBeforeTakingANewerFormat() {
        val remote = stamp(5).copy(version = 2, count = null)
        for ((local, synced, localChanged) in
            listOf(
                Triple(stamp(5), null, true),
                Triple(stamp(5), synced(5), false),
                Triple(stamp(5), synced(4), true),
                Triple(BLANK, null, false),
            )) {
            val question = Question.NewerFormat(remote, localChanged)
            assertEquals(Action.Ask(question), decide(local, remote, synced, 1))
        }
    }
}
