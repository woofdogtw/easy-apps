// Ported from rust/apps/easyvocabook/tests/sync.rs: synchronizes real databases with a folder that
// stands in for a server. The servers are tested in the sync module.
package tw.idv.woofdog.easyvocabook.sync

import java.io.File
import java.nio.file.Files
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import tw.idv.woofdog.easyvocabook.vocab.Answer as Practiced
import tw.idv.woofdog.easyvocabook.vocab.Cancel
import tw.idv.woofdog.easyvocabook.vocab.Database
import tw.idv.woofdog.easyvocabook.vocab.Date
import tw.idv.woofdog.easyvocabook.vocab.Entry
import tw.idv.woofdog.easyvocabook.vocab.Info
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Merged
import tw.idv.woofdog.easyvocabook.vocab.Moment
import tw.idv.woofdog.easyvocabook.vocab.Outcome as Result
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.WORD
import tw.idv.woofdog.easyvocabook.vocab.Word
import tw.idv.woofdog.easyvocabook.vocab.create
import tw.idv.woofdog.easyvocabook.vocab.probe
import tw.idv.woofdog.easyvocabook.vocab.sql
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Config
import tw.idv.woofdog.sync.Method
import tw.idv.woofdog.sync.Step
import tw.idv.woofdog.sync.SyncException

private const val NAME = "home.db"

/** The number of a word in the books. */
private fun id(place: Int) = 1_767_225_600L + place

/** Simple words, every second one of them practiced once. */
private fun words(count: Int): List<Word> =
    (0 until count).map { i ->
        Word(
            id(i),
            Entry(word = "word $i", cls = "noun", meanings = listOf("meaning $i")),
            Moment.of(Date(20_260_101), 8, 0, 0),
            1_767_225_600,
            if (i % 2 == 0) {
                listOf(Practiced(Moment.of(Date(20_260_102), 8, 0, i % 60L), WORD, Result.RIGHT))
            } else emptyList(),
        )
    }

private fun create(file: File, language: Language, words: List<Word>) =
    create(file, Info.of(language, "x"), words, Cancel())

/** Without the times and the number of answers. */
private fun simple(outcome: Outcome?): Outcome? =
    if (outcome is Outcome.Merged) {
        val m = outcome.merged
        Outcome.Merged(
            outcome.words,
            m.copy(lastModify = 0, wordsModify = 0, fromLocal = 0, fromRemote = 0),
        )
    } else outcome

private fun merged(words: Side?, sameAsLocal: Boolean, sameAsRemote: Boolean) =
    Outcome.Merged(words, Merged(sameAsLocal, sameAsRemote, 0, 0, 0, 0))

/** The remote side has got everything from here. */
private fun uploaded() = merged(Side.LOCAL, true, false)

private fun downloaded() = merged(Side.REMOTE, false, true)

/** The number of words and the time of their last change. */
private fun content(file: File): Pair<Int, Long> =
    Database.open(file).use { it.words(Cancel()).size to it.info.wordsModify }

private fun answers(file: File): Int =
    Database.open(file).use { db -> db.words(Cancel()).sumOf { it.log.size } }

private class Setup : AutoCloseable {
    val root: File = Files.createTempDirectory("sync").toFile()
    val remoteFolder = File(root, "remote").apply { mkdirs() }
    val local = File(root, "databases/$NAME")
    val remote = File(remoteFolder, NAME)
    val backup = File(root, "backups/$NAME")
    val temp = File(root, "temp")
    val state = File(root, "sync-state.json")

    init {
        local.parentFile.mkdirs()
        write(local, 2, 1000)
    }

    fun write(file: File, count: Int, time: Long) {
        file.delete()
        create(file, Language.ENGLISH, words(count))
        sql(file, "UPDATE db_info SET last_modify = $time, words_modify = $time")
    }

    /** Answers one question about the first word. */
    fun practice(file: File) =
        Database.open(file).use { it.record(id(0), listOf(WORD to Result.RIGHT), Cancel()) }

    fun task() =
        Task(
            local,
            NAME,
            Config(Method.FTP, testFolder = remoteFolder),
            "",
            state,
            File(root, "backups"),
            temp,
        )

    /** The question too, if there was one. */
    fun run(answer: Answer): Pair<Question?, Message.Done> {
        val messages = LinkedBlockingQueue<Message>()
        val sync = Sync.start(task()) { messages.put(it) }
        var asked: Question? = null
        while (true) {
            when (val message = messages.poll(60, TimeUnit.SECONDS) ?: error("no result")) {
                is Message.Progress,
                is Message.Secret -> {}
                is Message.Trust -> error("$message")
                is Message.Ask -> {
                    asked = message.question
                    sync.answer(answer)
                }
                is Message.Done -> {
                    checkLeftovers()
                    return asked to message
                }
            }
        }
    }

    fun checkLeftovers() {
        assertTrue(remoteFolder.listFiles()!!.size <= 1)
        assertEquals(0, temp.listFiles().orEmpty().size)
    }

    fun expect(outcome: Outcome) {
        val (asked, done) = run(Answer.NO)
        assertNull(asked)
        assertEquals(done.error?.toString(), outcome, simple(done.outcome))
    }

    override fun close() {
        root.deleteRecursively()
    }
}

class SyncTest {
    private val s = Setup()

    @After fun clean() = s.close()

    @Test
    fun copiesChangesInBothDirections() {
        s.expect(Outcome.Created)
        assertEquals(2 to 1000L, content(s.remote))
        s.expect(Outcome.Same)

        s.write(s.local, 3, 1100)
        s.expect(uploaded())
        assertEquals(3 to 1100L, content(s.remote))
        assertFalse(s.backup.exists())

        s.write(s.remote, 5, 1200)
        s.expect(downloaded())
        assertEquals(5 to 1200L, content(s.local))
        assertEquals(3 to 1100L, content(s.backup))
        s.expect(Outcome.Same)
    }

    @Test
    fun mergesPracticeWithoutAsking() {
        s.expect(Outcome.Created)
        s.practice(s.local)
        s.expect(merged(null, true, false))
        assertEquals(2, answers(s.remote))
        s.practice(s.remote)
        s.expect(merged(null, false, true))
        assertEquals(3, answers(s.local))

        // Both, and here with other words.
        s.practice(s.remote)
        s.write(s.local, 4, 1100)
        sql(
            s.local,
            "INSERT INTO practice VALUES (${id(0)}, 20260103080000, 'word', 1);" +
                "UPDATE db_info SET last_modify = last_modify + 1",
        )
        val (asked, done) = s.run(Answer.NO)
        assertNull(asked)
        val outcome = done.outcome as Outcome.Merged
        assertEquals(Side.LOCAL, outcome.words)
        // Words 0 and 2 come with one answer each; one of them is on the other side too.
        val m = outcome.merged
        assertEquals(2 to 3, m.fromLocal to m.fromRemote)
        assertTrue(!m.sameAsLocal && !m.sameAsRemote)
        assertArrayEquals(s.local.readBytes(), s.remote.readBytes())
        assertEquals((4 to 1100L) to 6, content(s.local) to answers(s.local))
        // No words were lost.
        assertFalse(s.backup.exists())
        s.expect(Outcome.Same)
    }

    @Test
    fun aNewFileTakesTheRemoteContent() {
        s.expect(Outcome.Created)
        // With and without remembering the last synchronization, as on another computer.
        for (remembers in listOf(true, false)) {
            if (!remembers) assertTrue(s.state.delete())
            s.local.delete()
            create(s.local, Language.ENGLISH, emptyList())
            s.expect(downloaded())
            assertEquals(2 to 1000L, content(s.local))
            s.expect(Outcome.Same)
        }
    }

    @Test
    fun neverUploadsANewFile() {
        s.local.delete()
        create(s.local, Language.ENGLISH, emptyList())
        val (asked, done) = s.run(Answer.YES)
        assertNull(asked)
        assertEquals(NAME, (done.error as SyncException.Missing).name)
        assertFalse(s.remote.exists())
    }

    @Test
    fun neverMixesTwoLanguages() {
        for (words in listOf(words(3), emptyList())) {
            s.remote.delete()
            create(s.remote, Language.JAPANESE, words)
            val before = s.remote.readBytes()
            val (asked, done) = s.run(Answer.YES)
            assertNull(asked)
            assertTrue("${done.error}", done.error is SyncException.Incompatible)
            assertArrayEquals(before, s.remote.readBytes())
            assertEquals(2 to 1000L, content(s.local))
        }
    }

    @Test
    fun neverReplacesEverythingWithNothingUnasked() {
        s.expect(Outcome.Created)
        s.write(s.local, 0, 2000)
        var (asked, done) = s.run(Answer.NO)
        assertTrue(asked is Question.Restored)
        assertTrue(done.error is SyncException.Stopped)
        assertEquals(2 to 1000L, content(s.remote))
        assertEquals(downloaded(), simple(s.run(Answer.KEEP_REMOTE).second.outcome))
        assertEquals(2 to 1000L, content(s.local))

        // It may have been on purpose.
        s.write(s.local, 0, 2000)
        done = s.run(Answer.KEEP_LOCAL).second
        assertEquals(merged(Side.LOCAL, false, false), simple(done.outcome))
        assertEquals(0, content(s.remote).first)
        assertEquals(2 to 1000L, content(s.backup))
        s.expect(Outcome.Same)
    }

    @Test
    fun asksWhenTheWordsOfBothSidesHaveChanged() {
        for ((remoteTime, outcome) in listOf(900L to uploaded(), 1100L to downloaded())) {
            Setup().use { s ->
                s.write(s.remote, 2, remoteTime)
                sql(s.remote, "UPDATE words SET note = 'changed'")
                val (asked, done) = s.run(Answer.NO)
                assertTrue(asked is Question.Conflict)
                assertTrue(done.error is SyncException.Stopped)
                assertEquals(2 to 1000L, content(s.local))
                assertEquals(2 to remoteTime, content(s.remote))
                assertFalse(s.backup.exists())

                assertEquals(outcome, simple(s.run(Answer.YES).second.outcome))
                val newer = maxOf(remoteTime, 1000)
                assertEquals(2 to newer, content(s.local))
                assertEquals(2 to newer, content(s.remote))
                assertEquals(2 to minOf(remoteTime, 1000), content(s.backup))
                s.expect(Outcome.Same)
            }
        }
    }

    @Test
    fun asksWhenAnOldFileWasRestored() {
        for (answer in listOf(Answer.KEEP_LOCAL, Answer.KEEP_REMOTE)) {
            Setup().use { s ->
                s.expect(Outcome.Created)
                s.write(s.local, 1, 500)
                val (asked, done) = s.run(Answer.NO)
                assertTrue(asked is Question.Restored)
                assertTrue(done.error is SyncException.Stopped)
                assertEquals(2 to 1000L, content(s.remote))

                val result = s.run(answer).second
                assertNull("${result.error}", result.error)
                val local = content(s.local)
                assertEquals(local, content(s.remote))
                if (answer == Answer.KEEP_LOCAL) {
                    assertEquals(1, local.first)
                    // Newer than what other computers have, so that they take it.
                    assertTrue(local.second > 1000)
                    assertEquals(2 to 1000L, content(s.backup))
                } else {
                    assertEquals(2 to 1000L, local)
                    assertEquals(1 to 500L, content(s.backup))
                }
                s.expect(Outcome.Same)
            }
        }
    }

    @Test
    fun asksBeforeTakingAFileItCannotOpen() {
        s.expect(Outcome.Created)
        s.write(s.remote, 2, 1200)
        sql(s.remote, "UPDATE db_info SET version = 2")
        val (asked, done) = s.run(Answer.NO)
        assertFalse((asked as Question.NewerFormat).localChanged)
        assertTrue(done.error is SyncException.Stopped)
        assertEquals(2 to 1000L, content(s.local))
        assertEquals(Outcome.Replaced, s.run(Answer.YES).second.outcome)
        assertEquals(2L, probe(s.local)!!.version)
        assertEquals(2 to 1000L, content(s.backup))
    }

    @Test
    fun leavesDamagedFilesAlone() {
        s.remote.writeText("<html>not a database</html>")
        assertTrue(s.run(Answer.YES).second.error is SyncException.RemoteInvalid)
        assertEquals(2 to 1000L, content(s.local))
        s.remote.delete()
        s.local.writeText("nothing")
        assertTrue(s.run(Answer.YES).second.error != null)
        assertFalse(s.remote.exists())
    }

    @Test
    fun canBeCancelledUntilAFileIsReplaced() {
        s.expect(Outcome.Created)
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
                assertEquals(uploaded(), simple(message.outcome))
                break
            }
        }
        assertEquals(3 to 1100L, content(s.remote))
    }
}
