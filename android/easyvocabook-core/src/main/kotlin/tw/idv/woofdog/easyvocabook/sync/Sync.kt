// Runs a synchronization in the background, and talks to the user interface. Logging in and the
// remotes are shared with the other apps, in the module `:sync`.
package tw.idv.woofdog.easyvocabook.sync

import java.io.File
import java.util.concurrent.BlockingQueue
import java.util.concurrent.LinkedBlockingQueue
import kotlin.concurrent.thread
import tw.idv.woofdog.sync.Access
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Config
import tw.idv.woofdog.sync.Gate
import tw.idv.woofdog.sync.Identity
import tw.idv.woofdog.sync.Remote
import tw.idv.woofdog.sync.Step
import tw.idv.woofdog.sync.SyncException
import tw.idv.woofdog.sync.openRemote

class Task(
    /** The local file. The remote one has the same name. */
    val file: File,
    val name: String,
    val config: Config,
    /** The password, the passphrase of the key file, or the refresh token of a service. */
    val secret: String,
    /** The file with the [State]. */
    val state: File,
    /** The folder for files that are about to be replaced. */
    val backups: File,
    /** The folder for temporary files. */
    val temp: File,
    /** Gives the access to a service instead of [secret], when the system has the login. */
    val access: Access? = null,
    val format: BookFormat = VocabFormat,
)

sealed interface Message {
    data class Progress(val step: Step) : Message

    /** The server is not known yet, or has changed. Answer with YES or NO. */
    data class Trust(val identity: Identity) : Message

    data class Ask(val question: Question) : Message

    /** The service has given out a new token, which replaces the secret of the task. */
    data class Secret(val token: String) : Message

    /** Exactly one of them is set. */
    data class Done(val outcome: Outcome?, val error: SyncException?) : Message
}

/** The side of the engine that talks to the user interface. */
internal class Talk(
    private val gate: Gate,
    private val send: (Message) -> Unit,
    private val answers: BlockingQueue<Answer>,
) {
    fun step(step: Step) {
        if (step == Step.REPLACE) gate.commit() else gate.pass()
        send(Message.Progress(step))
    }

    fun ask(question: Message): Answer {
        gate.pass()
        send(question)
        return answers.take()
    }
}

/**
 * A running synchronization, on a thread of its own. The listener gets the messages on that thread,
 * and has to pass them on quickly. The last one is [Message.Done], unless it was cancelled.
 */
class Sync private constructor(private val listener: (Message) -> Unit) {
    private val gate = Gate()
    private val answers = LinkedBlockingQueue<Answer>()
    private val lock = Any()
    private var remote: Remote? = null
    private var cancelled = false
    private lateinit var worker: Thread

    /** See [Gate.pause]. */
    fun pause() = gate.pause()

    fun resume() = gate.resume()

    fun answer(answer: Answer) {
        answers.put(answer)
    }

    /** Closes the connections at once. No message comes after this. */
    fun cancel() {
        synchronized(lock) {
            if (cancelled) return
            cancelled = true
            remote?.abort()
        }
        worker.interrupt()
    }

    /** Waits until it is done or cancelled. */
    fun join() = worker.join()

    /** Under the lock, so that nothing comes after [cancel]. The listener must not block. */
    private fun send(message: Message) = synchronized(lock) { if (!cancelled) listener(message) }

    private fun run(task: Task, remoteFor: (Task, String?, (String) -> Unit) -> Remote) {
        val done =
            try {
                Message.Done(work(task, remoteFor), null)
            } catch (e: SyncException) {
                Message.Done(null, e)
            } catch (_: InterruptedException) {
                return
            } catch (e: Exception) {
                Message.Done(null, SyncException.Local(e))
            }
        send(done)
    }

    private fun work(task: Task, remoteFor: (Task, String?, (String) -> Unit) -> Remote): Outcome {
        val trusted = State.load(task.state).trusted[task.config.server]
        val remote = remoteFor(task, trusted) { send(Message.Secret(it)) }
        synchronized(lock) {
            if (cancelled) throw InterruptedException()
            this.remote = remote
        }
        try {
            return Engine(task, remote, Talk(gate, ::send, answers)).run()
        } finally {
            synchronized(lock) { if (!cancelled) remote.close() }
        }
    }

    companion object {
        fun start(task: Task, listener: (Message) -> Unit): Sync =
            start(task, listener) { t, trusted, renewed ->
                openRemote(t.config, t.secret, t.access, trusted, renewed)
            }

        /** With another remote, for the tests. */
        internal fun start(
            task: Task,
            listener: (Message) -> Unit,
            remoteFor: (Task, String?, (String) -> Unit) -> Remote,
        ): Sync {
            val sync = Sync(listener)
            sync.worker =
                thread(name = "sync", isDaemon = true, start = false) { sync.run(task, remoteFor) }
            sync.worker.start()
            return sync
        }
    }
}
