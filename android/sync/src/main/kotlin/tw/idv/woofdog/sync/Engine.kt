package tw.idv.woofdog.sync

import java.io.File
import java.nio.file.Files
import java.util.Timer
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.schedule

/** How often an upload is tried when the server has not stored it correctly. */
private const val ATTEMPTS = 3

/** The step that cannot be cancelled must not take forever. */
private const val REPLACE_TIMEOUT_MS = 60_000L

/** Of the folders for temporary files. */
private const val PREFIX = "sync-"

private const val LEFTOVER_AGE_MS = 24 * 60 * 60 * 1000L

enum class Step(val percent: Int) {
    CONNECT(0),
    COMPARE(20),
    UPLOAD(45),
    VERIFY(70),

    /** Replaces the file on either side. It cannot be cancelled any more. */
    REPLACE(90),
}

enum class Outcome {
    SAME,

    /** There was no remote file before. */
    CREATED,

    /** The remote file has been replaced. */
    UPLOADED,

    /** The old local file has been backed up. */
    DOWNLOADED,
}

/** Where the files of one synchronization are kept until it is done. */
private class Copies(val folder: File, val local: Stamp) {
    val localCopy
        get() = File(folder, "local.db")

    val remoteCopy
        get() = File(folder, "remote.db")
}

/** The steps of a synchronization. */
internal class Engine(
    private val task: Task,
    private val remote: Remote,
    private val talk: Talk,
) {
    private val format = task.format

    fun run(): Outcome {
        talk.step(Step.CONNECT)
        connect()

        talk.step(Step.COMPARE)
        val folder = makeFolder()
        try {
            val files = copyLocal(folder)
            val remoteStamp = download(files)
            val location = task.config.location(task.name)
            val synced = State.load(task.state).synced[location]
            return when (val action = decide(files.local, remoteStamp, synced, format.version)) {
                Action.Nothing -> {
                    remember(files.local.lastModify)
                    Outcome.SAME
                }
                Action.Missing -> throw SyncException.Missing(task.name)
                Action.Upload -> upload(files, null, false)
                Action.Download -> replaceLocal(files, remoteStamp)
                is Action.Ask -> ask(files, remoteStamp, action.question)
            }
        } finally {
            folder.deleteRecursively()
        }
    }

    private fun ask(files: Copies, remote: Stamp?, question: Question): Outcome {
        val answer = talk.ask(Message.Ask(question))
        val upload =
            when {
                question is Question.Conflict && answer == Answer.YES ->
                    question.local.lastModify > question.remote.lastModify
                question is Question.Restored && answer == Answer.KEEP_LOCAL -> true
                question is Question.Restored && answer == Answer.KEEP_REMOTE -> false
                question is Question.NewerFormat && answer == Answer.YES -> false
                else -> throw SyncException.Stopped()
            }
        if (!upload) return replaceLocal(files, remote)
        // The server may have closed the connection while the user was thinking.
        connect()
        // Older programs only compare the times. They would bring back the remote file.
        val stamp =
            if (question is Question.Restored)
                maxOf(System.currentTimeMillis() / 1000, question.remote.lastModify + 1)
            else null
        return upload(files, stamp, true)
    }

    private fun connect() {
        while (true) {
            val identity =
                try {
                    remote.connect()
                    return
                } catch (e: SyncException.Untrusted) {
                    e.identity
                }
            if (talk.ask(Message.Trust(identity)) != Answer.YES) {
                throw SyncException.Untrusted(identity)
            }
            remote.trust(identity.fingerprint)
            // If this fails, the user is asked again next time.
            runCatching {
                State.update(task.state) {
                    it.copy(trusted = it.trusted + (identity.server to identity.fingerprint))
                }
            }
        }
    }

    private fun makeFolder(): File = local {
        task.temp.mkdirs()
        removeLeftovers(task.temp)
        Files.createTempDirectory(task.temp.toPath(), PREFIX).toFile()
    }

    /** The copy is what gets compared and uploaded, whatever happens to the file meanwhile. */
    private fun copyLocal(folder: File): Copies {
        val copy = File(folder, "local.db")
        local { format.copy(task.file, copy) }
        val local = local { format.inspect(copy) } ?: throw SyncException.LocalInvalid()
        if (local.version > format.version) throw SyncException.LocalInvalid()
        return Copies(folder, local)
    }

    private fun download(files: Copies): Stamp? {
        val content = remote.download(task.name) ?: return null
        local { files.remoteCopy.writeBytes(content) }
        // A damaged file must not be replaced without anybody noticing.
        return try {
            format.inspect(files.remoteCopy)
        } catch (e: InterruptedException) {
            throw e
        } catch (_: Exception) {
            null
        } ?: throw SyncException.RemoteInvalid()
    }

    /**
     * Sends the file under a temporary name, and gives it its real name when it has arrived
     * undamaged. So there is a complete file on the server at any time.
     */
    private fun upload(files: Copies, stamp: Long?, backup: Boolean): Outcome {
        val lastModify = stamp ?: files.local.lastModify
        if (stamp != null) local { format.stamp(files.localCopy, stamp) }
        if (backup) backUp(files.remoteCopy)
        val outcome = if (files.remoteCopy.exists()) Outcome.UPLOADED else Outcome.CREATED
        val temp = ".${task.name}"
        val content = local { files.localCopy.readBytes() }
        var attempts = 0
        while (true) {
            talk.step(Step.UPLOAD)
            remote.remove(temp)
            remote.upload(temp, content)
            talk.step(Step.VERIFY)
            if (remote.download(temp)?.contentEquals(content) == true) break
            attempts += 1
            if (attempts == ATTEMPTS) {
                runCatching { remote.remove(temp) }
                throw SyncException.Damaged()
            }
        }
        talk.step(Step.REPLACE)
        inTime { remote.replace(temp, task.name) }
        remember(lastModify)
        if (stamp != null && isUnchanged(files)) {
            // Without this, the next synchronization would only find the remote file changed, and
            // download the same content again.
            local { format.stamp(task.file, stamp) }
        }
        return outcome
    }

    private fun inTime(block: () -> Unit) {
        val late = AtomicBoolean(false)
        val timer = Timer(true)
        timer.schedule(REPLACE_TIMEOUT_MS) {
            late.set(true)
            remote.abort()
        }
        try {
            block()
        } catch (e: SyncException) {
            throw if (late.get()) SyncException.Network("timeout") else e
        } finally {
            timer.cancel()
        }
    }

    private fun replaceLocal(files: Copies, remote: Stamp?): Outcome {
        remote ?: throw SyncException.RemoteInvalid()
        talk.step(Step.REPLACE)
        if (!isUnchanged(files)) throw SyncException.LocalChanged()
        backUp(files.localCopy)
        local { format.copy(files.remoteCopy, task.file) }
        remember(remote.lastModify)
        return Outcome.DOWNLOADED
    }

    private fun isUnchanged(files: Copies): Boolean =
        try {
            format.inspect(task.file) == files.local
        } catch (e: InterruptedException) {
            throw e
        } catch (_: Exception) {
            false
        }

    /** Keeps the last replaced version of each file. */
    private fun backUp(file: File) = local {
        task.backups.mkdirs()
        format.copy(file, File(task.backups, task.name))
    }

    private fun remember(lastModify: Long) {
        val location = task.config.location(task.name)
        // If this fails, the next synchronization asks more than necessary, but loses nothing.
        runCatching {
            State.update(task.state) { it.copy(synced = it.synced + (location to lastModify)) }
        }
    }
}

/** Turns the failures of local files into [SyncException.Local]. */
private inline fun <T> local(block: () -> T): T =
    try {
        block()
    } catch (e: InterruptedException) {
        throw e
    } catch (e: SyncException) {
        throw e
    } catch (e: Exception) {
        throw SyncException.Local(e)
    }

/** Removes what is left when the program was killed. Newer files may belong to another run. */
private fun removeLeftovers(temp: File) {
    val now = System.currentTimeMillis()
    for (file in temp.listFiles().orEmpty()) {
        if (file.name.startsWith(PREFIX) && now - file.lastModified() > LEFTOVER_AGE_MS) {
            file.deleteRecursively()
        }
    }
}
