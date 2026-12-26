// Ported from rust/apps/easyhealthrecord/tests/sync.rs: synchronizes real databases with a folder
// that stands in for a server. The servers are tested in the sync module.
package tw.idv.woofdog.easyhealthrecord.sync

import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import androidx.sqlite.execSQL
import java.io.File
import java.math.BigDecimal
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import tw.idv.woofdog.easyhealthrecord.health.Cancel
import tw.idv.woofdog.easyhealthrecord.health.Database
import tw.idv.woofdog.easyhealthrecord.health.Date
import tw.idv.woofdog.easyhealthrecord.health.Entry
import tw.idv.woofdog.easyhealthrecord.health.HealthFormat
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.Moment
import tw.idv.woofdog.easyhealthrecord.health.Record
import tw.idv.woofdog.easyhealthrecord.health.Records
import tw.idv.woofdog.easyhealthrecord.health.create
import tw.idv.woofdog.easyhealthrecord.health.probe
import tw.idv.woofdog.easyhealthrecord.health.stamp
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Message
import tw.idv.woofdog.sync.NAME
import tw.idv.woofdog.sync.Outcome
import tw.idv.woofdog.sync.Question
import tw.idv.woofdog.sync.Setup
import tw.idv.woofdog.sync.Step
import tw.idv.woofdog.sync.Sync
import tw.idv.woofdog.sync.SyncException

/** The local file and the remote folder, with real databases. */
internal class HealthSetup : Setup(HealthFormat) {
    init {
        start()
    }

    /** [count] records of each kind. */
    override fun write(file: File, count: Int, lastModify: Long) {
        file.delete()
        var records = Records()
        for (kind in Kind.entries) {
            val values = kind.fields.map { BigDecimal.ONE }
            val list =
                (1..count).map {
                    Record(it.toLong(), Entry(Moment.of(Date(20260101), 7, 30), values))
                }
            records = records.with(kind, list)
        }
        create(file, "x", records, Cancel())
        stamp(file, lastModify)
    }

    override fun blank(file: File) {
        file.delete()
        create(file, "x", Records(), Cancel())
    }

    override fun content(file: File) = read(file)
}

/** The number of records of each kind and the time of the last change. */
internal fun content(file: File) = read(file)

private fun read(file: File): Pair<Int, Long> =
    Database.open(file).use { it.records(Kind.WEIGHT, Cancel()).size to it.info.lastModify }

class SyncTest {
    private val s = HealthSetup()

    @After fun clean() = s.close()

    @Test
    fun copiesChangesInBothDirections() {
        s.expect(Outcome.CREATED)
        assertEquals(2 to 1000L, content(s.remote))
        s.expect(Outcome.SAME)

        s.write(s.local, 3, 1100)
        s.expect(Outcome.UPLOADED)
        assertEquals(3 to 1100L, content(s.remote))
        assertFalse(s.backup.exists())

        s.write(s.remote, 5, 1200)
        s.expect(Outcome.DOWNLOADED)
        assertEquals(5 to 1200L, content(s.local))
        assertEquals(3 to 1100L, content(s.backup))
        s.expect(Outcome.SAME)
    }

    @Test
    fun aNewFileTakesTheRemoteContent() {
        s.expect(Outcome.CREATED)
        // With and without remembering the last synchronization, as on another device.
        for (remembers in listOf(true, false)) {
            if (!remembers) assertTrue(s.state.delete())
            s.blank(s.local)
            s.expect(Outcome.DOWNLOADED)
            assertEquals(2 to 1000L, content(s.local))
            s.expect(Outcome.SAME)
        }
    }

    @Test
    fun neverUploadsANewFile() {
        s.blank(s.local)
        val (asked, done) = s.run(Answer.YES)
        assertNull(asked)
        assertEquals(NAME, (done.error as SyncException.Missing).name)
        assertFalse(s.remote.exists())
    }

    @Test
    fun neverReplacesEverythingWithNothingUnasked() {
        s.expect(Outcome.CREATED)
        s.write(s.local, 0, 2000)
        val (asked, done) = s.run(Answer.NO)
        assertTrue(asked is Question.Restored)
        assertTrue(done.error is SyncException.Stopped)
        assertEquals(2 to 1000L, content(s.remote))
        assertEquals(Outcome.DOWNLOADED, s.run(Answer.KEEP_REMOTE).second.outcome)
        assertEquals(2 to 1000L, content(s.local))

        // It may have been on purpose.
        s.write(s.local, 0, 2000)
        assertEquals(Outcome.UPLOADED, s.run(Answer.KEEP_LOCAL).second.outcome)
        assertEquals(0, content(s.remote).first)
        assertEquals(2 to 1000L, content(s.backup))
        s.expect(Outcome.SAME)
    }

    @Test
    fun asksWhenBothSidesHaveChanged() {
        for ((remoteTime, outcome) in
            listOf(900L to Outcome.UPLOADED, 1100L to Outcome.DOWNLOADED)) {
            HealthSetup().use { s ->
                s.write(s.remote, 4, remoteTime)
                val (asked, done) = s.run(Answer.NO)
                assertTrue(asked is Question.Conflict)
                assertTrue(done.error is SyncException.Stopped)
                assertEquals(2 to 1000L, content(s.local))
                assertEquals(4 to remoteTime, content(s.remote))
                assertFalse(s.backup.exists())

                assertEquals(outcome, s.run(Answer.YES).second.outcome)
                val (winner, loser) =
                    if (outcome == Outcome.UPLOADED) (2 to 1000L) to (4 to remoteTime)
                    else (4 to remoteTime) to (2 to 1000L)
                assertEquals(winner, content(s.local))
                assertEquals(winner, content(s.remote))
                assertEquals(loser, content(s.backup))
                s.expect(Outcome.SAME)
            }
        }
    }

    @Test
    fun asksWhenAnOldFileWasRestored() {
        for (answer in listOf(Answer.KEEP_LOCAL, Answer.KEEP_REMOTE)) {
            HealthSetup().use { s ->
                s.expect(Outcome.CREATED)
                s.write(s.local, 1, 500)
                val (asked, done) = s.run(Answer.NO)
                assertTrue(asked is Question.Restored)
                assertTrue(done.error is SyncException.Stopped)
                assertEquals(2 to 1000L, content(s.remote))

                assertNull(s.run(answer).second.error)
                val (local, remote) = content(s.local) to content(s.remote)
                assertEquals(local, remote)
                if (answer == Answer.KEEP_LOCAL) {
                    assertEquals(1, local.first)
                    // Newer than what other devices have, so that they take it.
                    assertTrue(local.second > 1000)
                    assertEquals(2 to 1000L, content(s.backup))
                } else {
                    assertEquals(2 to 1000L, local)
                    assertEquals(1 to 500L, content(s.backup))
                }
                s.expect(Outcome.SAME)
            }
        }
    }

    @Test
    fun asksBeforeTakingAFileItCannotOpen() {
        s.expect(Outcome.CREATED)
        s.write(s.remote, 2, 1200)
        BundledSQLiteDriver().open(s.remote.path).use {
            it.execSQL("UPDATE db_info SET version = 3")
        }
        val (asked, done) = s.run(Answer.NO)
        assertFalse((asked as Question.NewerFormat).localChanged)
        assertTrue(done.error is SyncException.Stopped)
        assertEquals(2 to 1000L, content(s.local))
        assertEquals(Outcome.DOWNLOADED, s.run(Answer.YES).second.outcome)
        assertEquals(3L, probe(s.local)!!.version)
        assertEquals(2 to 1000L, content(s.backup))
    }

    @Test
    fun leavesDamagedFilesAlone() {
        s.remote.writeText("<html>not a database</html>")
        assertTrue(s.run(Answer.YES).second.error is SyncException.RemoteInvalid)
        assertEquals(2 to 1000L, content(s.local))
        assertTrue(s.remote.delete())
        s.local.writeText("nothing")
        assertTrue(s.run(Answer.YES).second.error != null)
        assertFalse(s.remote.exists())
    }

    @Test
    fun canBeCancelledUntilAFileIsReplaced() {
        s.expect(Outcome.CREATED)
        s.write(s.local, 3, 1100)
        val messages = LinkedBlockingQueue<Message>()
        var sync = Sync.start(s.task()) { messages.put(it) }
        assertTrue(sync.pause())
        // Only what had started before goes on.
        Thread.sleep(300)
        for (message in messages) {
            assertFalse(message == Message.Progress(Step.REPLACE) || message is Message.Done)
        }
        sync.cancel()
        sync.join()
        assertTrue(messages.none { it is Message.Done })
        s.checkLeftovers()
        assertEquals(2 to 1000L, content(s.remote))

        messages.clear()
        sync = Sync.start(s.task()) { messages.put(it) }
        sync.pause()
        sync.resume()
        while (true) {
            val message = messages.poll(60, TimeUnit.SECONDS) ?: error("no result")
            if (message == Message.Progress(Step.REPLACE)) assertFalse(sync.pause())
            if (message is Message.Done) {
                assertEquals(Outcome.UPLOADED, message.outcome)
                break
            }
        }
        assertEquals(3 to 1100L, content(s.remote))
    }
}
