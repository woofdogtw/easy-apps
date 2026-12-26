// Ported from the tests in rust/apps/easyvocabook/src/sync/task.rs.
package tw.idv.woofdog.easyvocabook.sync

import java.io.File
import java.nio.file.Files
import java.util.concurrent.LinkedBlockingQueue
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Merged
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.Stamp
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Config
import tw.idv.woofdog.sync.Gate
import tw.idv.woofdog.sync.Identity
import tw.idv.woofdog.sync.Remote
import tw.idv.woofdog.sync.SyncException

/** Files that only contain the time of their last change. */
private object TimeFormat : BookFormat {
    override val version = 1L

    override fun inspect(file: File) =
        file.readText().toLongOrNull()?.let { Stamp(1, Language.OTHER, it, it, 1) }

    override fun copy(from: File, to: File) {
        from.copyTo(to, overwrite = true)
    }

    override fun merge(local: File, remote: File, out: File, words: Side, renew: Boolean): Merged {
        val from = if (words == Side.LOCAL) local else remote
        from.copyTo(out, overwrite = true)
        val time = from.readText().toLong()
        return Merged(words == Side.LOCAL, words == Side.REMOTE, time, time, 0, 0)
    }
}

private class FakeServer(
    val files: MutableMap<String, ByteArray> = mutableMapOf(),
    /** How many uploads arrive damaged. */
    val damage: Int = 0,
    val fingerprint: String? = null,
    var trusted: String? = null,
    /** Written to this local file while the remote one is downloaded. */
    val interfere: File? = null,
) : Remote {
    var uploads = 0

    override fun connect() {
        if (fingerprint != null && trusted != fingerprint) {
            throw SyncException.Untrusted(Identity("server", fingerprint, trusted))
        }
    }

    override fun trust(fingerprint: String) {
        trusted = fingerprint
    }

    override fun download(name: String): ByteArray? {
        interfere?.writeText("6")
        return files[name]
    }

    override fun upload(name: String, content: ByteArray) {
        uploads += 1
        files[name] = if (uploads <= damage) content.copyOfRange(1, content.size) else content
    }

    override fun remove(name: String) {
        files.remove(name)
    }

    override fun replace(from: String, to: String) {
        files[to] = files.remove(from)!!
    }

    override fun close() {}

    override fun abort() {}
}

class EngineTest {
    private val folder = Files.createTempDirectory("engine").toFile()

    @After fun clean() = folder.deleteRecursively().let {}

    private fun task(): Task {
        val file = File(folder, "a.db")
        file.writeText("5")
        return Task(
            file,
            "a.db",
            Config(),
            "",
            File(folder, "state.json"),
            File(folder, "backups"),
            File(folder, "temp"),
            format = TimeFormat,
        )
    }

    /** Gives the same answer to each question. */
    private fun synchronize(task: Task, server: FakeServer, answer: Answer): Outcome {
        val answers = LinkedBlockingQueue(listOf(answer, answer))
        try {
            return Engine(task, server, Talk(Gate(), {}, answers)).run()
        } finally {
            assertEquals(0, task.temp.listFiles().orEmpty().size)
        }
    }

    private inline fun <reified E : SyncException> failure(block: () -> Unit): E {
        try {
            block()
        } catch (e: SyncException) {
            if (e is E) return e
            throw e
        }
        fail("no ${E::class.simpleName}")
        throw IllegalStateException()
    }

    private fun remember(task: Task, time: Long) =
        State.update(task.state) {
            it.copy(synced = mapOf(task.config.location("a.db") to Synced(time, time)))
        }

    @Test
    fun triesAgainWhenAnUploadIsDamaged() {
        val task = task()
        val server = FakeServer(damage = 2)
        assertEquals(Outcome.Created, synchronize(task, server, Answer.NO))
        assertEquals(3, server.uploads)
        assertEquals(1, server.files.size)
        assertArrayEquals("5".toByteArray(), server.files["a.db"])
    }

    @Test
    fun keepsTheRemoteFileWhenAllUploadsAreDamaged() {
        val task = task()
        remember(task, 4)
        val server = FakeServer(mutableMapOf("a.db" to "4".toByteArray()), damage = Int.MAX_VALUE)
        failure<SyncException.Damaged> { synchronize(task, server, Answer.NO) }
        assertEquals(3, server.uploads)
        assertEquals(1, server.files.size)
        assertArrayEquals("4".toByteArray(), server.files["a.db"])
    }

    @Test
    fun asksBeforeTrustingAServer() {
        val task = task()
        val server = FakeServer(fingerprint = "new", trusted = "old")
        val e = failure<SyncException.Untrusted> { synchronize(task, server, Answer.NO) }
        assertEquals("old", e.identity.previous)
        assertTrue(server.files.isEmpty())
        assertTrue(State.load(task.state).trusted.isEmpty())

        assertEquals(Outcome.Created, synchronize(task, server, Answer.YES))
        assertEquals("new", State.load(task.state).trusted["server"])
    }

    @Test
    fun neverOverwritesAFileThatChangedMeanwhile() {
        val task = task()
        remember(task, 5)
        val server = FakeServer(mutableMapOf("a.db" to "9".toByteArray()), interfere = task.file)
        failure<SyncException.LocalChanged> { synchronize(task, server, Answer.NO) }
        assertEquals("6", task.file.readText())
    }

    @Test
    fun keepsTheStateInTheFormatOfTheDesktopVersion() {
        val task = task()
        remember(task, 5)
        val text = task.state.readText()
        assertTrue(text, "\"last_modify\": 5" in text && "\"words_modify\": 5" in text)
        val location = task.config.location("a.db")
        assertEquals(Synced(5, 5), State.load(task.state).synced[location])
    }
}
