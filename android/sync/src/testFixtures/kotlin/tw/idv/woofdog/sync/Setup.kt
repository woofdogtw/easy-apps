// What the tests of the synchronization share: those here, with files of a simple format, and
// those of each app, with its real databases.
package tw.idv.woofdog.sync

import java.io.File
import java.nio.file.Files
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue

const val NAME = "home.db"

/**
 * One side of a synchronization: a local folder, and a folder that stands in for a server. The
 * local file starts with two entries, last changed at 1000.
 */
abstract class Setup(private val format: Format) : AutoCloseable {
    val root: File = Files.createTempDirectory("sync").toFile()
    val remoteFolder = File(root, "remote").apply { mkdirs() }
    val local = File(root, "files/$NAME")
    val remote = File(remoteFolder, NAME)
    val backup = File(root, "backups/$NAME")
    val temp = File(root, "temp")
    val state = File(root, "sync-state.json")

    /** A file with [count] entries. */
    abstract fun write(file: File, count: Int, lastModify: Long)

    /** A new file without entries, as the program creates it. */
    abstract fun blank(file: File)

    /** The number of entries and the time of the last change. */
    abstract fun content(file: File): Pair<Int, Long>

    /** Called by the subclass when it is ready to write. */
    protected fun start() {
        local.parentFile.mkdirs()
        write(local, 2, 1000)
    }

    fun task(config: Config = Config(Method.FTP, testFolder = remoteFolder), secret: String = "") =
        Task(local, NAME, config, secret, format, state, File(root, "backups"), temp)

    /** The question too, if there was one. */
    fun run(answer: Answer, task: Task = task()): Pair<Question?, Message.Done> {
        val messages = LinkedBlockingQueue<Message>()
        val sync = Sync.start(task) { messages.put(it) }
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
        assertEquals(done.error?.toString(), outcome, done.outcome)
    }

    override fun close() {
        root.deleteRecursively()
    }
}
