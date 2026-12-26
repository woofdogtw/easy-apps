// Ported from rust/apps/easycashaccount/src/sync/decide.rs.
package tw.idv.woofdog.sync

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private fun stamp(lastModify: Long) = Stamp(2, lastModify, 1)

private fun check(local: Long, remote: Long?, synced: Long?) =
    decide(stamp(local), remote?.let(::stamp), synced, 2)

class DecideTest {
    @Test
    fun copiesTheSideThatHasChanged() {
        assertEquals(Action.Upload, check(5, null, null))
        assertEquals(Action.Upload, check(5, null, 5))
        assertEquals(Action.Nothing, check(5, 5, null))
        assertEquals(Action.Nothing, check(5, 5, 3))
        assertEquals(Action.Upload, check(7, 5, 5))
        assertEquals(Action.Download, check(5, 7, 5))
        // Somebody has put an older file on the server.
        assertEquals(Action.Download, check(5, 3, 5))
    }

    @Test
    fun asksWhenChangesWouldBeLost() {
        fun conflict(local: Long, remote: Long) =
            Action.Ask(Question.Conflict(stamp(local), stamp(remote)))
        assertEquals(conflict(7, 6), check(7, 6, 5))
        assertEquals(conflict(6, 7), check(6, 7, 5))
        assertEquals(conflict(6, 7), check(6, 7, null))
        assertEquals(conflict(0, 7), check(0, 7, null))
        assertEquals(Action.Ask(Question.Restored(stamp(3), stamp(5))), check(3, 5, 5))
    }

    @Test
    fun asksBeforeTakingANewerFormat() {
        for ((synced, localChanged) in listOf(null to true, 5L to false, 4L to true)) {
            val remote = stamp(5).copy(version = 3)
            val question = Question.NewerFormat(remote, localChanged)
            assertEquals(Action.Ask(question), decide(stamp(5), remote, synced, 2))
        }
    }

    @Test
    fun replacesBlankFilesWithoutAsking() {
        val blank = stamp(0).copy(count = 0)
        // The times when they were last the same: never, with this remote file, and another one.
        for (synced in listOf(null, 5L, 3L, 0L)) {
            assertEquals(Action.Download, decide(blank, stamp(5), synced, 2))
            assertEquals(Action.Upload, decide(stamp(5), blank, synced, 2))
        }
        assertEquals(Action.Nothing, decide(blank, blank, null, 2))
        for (synced in listOf(null, 0L, 5L)) {
            assertEquals(Action.Missing, decide(blank, null, synced, 2))
        }
        // All transactions may have been deleted on purpose, and old files may have no time.
        for (local in listOf(stamp(4).copy(count = 0), stamp(0))) {
            assertEquals(Action.Upload, decide(local, null, null, 2))
            val action = decide(local, stamp(5), 5, 2)
            assertTrue((action as Action.Ask).question is Question.Restored)
        }
        // Newer than the remote file, but that must not replace everything with nothing.
        val emptied = stamp(9).copy(count = 0)
        val action = decide(emptied, stamp(5), 5, 2)
        assertTrue((action as Action.Ask).question is Question.Restored)
        val newer = stamp(5).copy(version = 3)
        val question = Question.NewerFormat(newer, false)
        assertEquals(Action.Ask(question), decide(blank, newer, null, 2))
    }
}
