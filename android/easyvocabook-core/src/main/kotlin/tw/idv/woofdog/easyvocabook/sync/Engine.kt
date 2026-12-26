// The steps of a synchronization. See chapter 10 of `doc/easyvocabook/rust-spec.md`.
package tw.idv.woofdog.easyvocabook.sync

import java.io.File
import java.nio.file.Files
import java.util.Timer
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.schedule
import tw.idv.woofdog.easyvocabook.vocab.Merged
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.Stamp
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Remote
import tw.idv.woofdog.sync.Step
import tw.idv.woofdog.sync.SyncException

/** How often an upload is tried when the server has not stored it correctly. */
private const val ATTEMPTS = 3

/** The step that cannot be cancelled must not take forever. */
private const val REPLACE_TIMEOUT_MS = 60_000L

/** Of the folders for temporary files. */
private const val PREFIX = "sync-"

private const val LEFTOVER_AGE_MS = 24 * 60 * 60 * 1000L

sealed interface Outcome {
    data object Same : Outcome

    /** There was no remote file before. */
    data object Created : Outcome

    /** The remote file had a newer format, and has replaced the local one. */
    data object Replaced : Outcome

    data class Merged(
        /** The words of this side have replaced the others, if they were different. */
        val words: Side?,
        val merged: tw.idv.woofdog.easyvocabook.vocab.Merged,
    ) : Outcome
}

/** Where the files of one synchronization are kept until it is done. */
private class Copies(val folder: File, val local: Stamp) {
    val localCopy
        get() = File(folder, "local.db")

    val remoteCopy
        get() = File(folder, "remote.db")

    val mergedCopy
        get() = File(folder, "merged.db")
}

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
                    remember(files.local.lastModify, files.local.wordsModify)
                    Outcome.Same
                }
                Action.Missing -> throw SyncException.Missing(task.name)
                Action.OtherLanguage -> throw SyncException.Incompatible()
                Action.Create -> {
                    upload(files.localCopy)
                    remember(files.local.lastModify, files.local.wordsModify)
                    Outcome.Created
                }
                is Action.Merge -> {
                    remoteStamp ?: throw SyncException.RemoteInvalid()
                    merge(files, remoteStamp, action.side, null)
                }
                is Action.Ask -> ask(files, action.question)
            }
        } finally {
            folder.deleteRecursively()
        }
    }

    private fun ask(files: Copies, question: Question): Outcome {
        val answer = talk.ask(Message.Ask(question))
        val (remote, side) =
            when {
                question is Question.Conflict && answer == Answer.YES -> {
                    val isNewer = question.local.wordsModify > question.remote.wordsModify
                    question.remote to if (isNewer) Side.LOCAL else Side.REMOTE
                }
                question is Question.Restored && answer == Answer.KEEP_LOCAL ->
                    question.remote to Side.LOCAL
                question is Question.Restored && answer == Answer.KEEP_REMOTE ->
                    question.remote to Side.REMOTE
                question is Question.NewerFormat && answer == Answer.YES -> {
                    replaceLocal(files, files.remoteCopy, true)
                    remember(question.remote.lastModify, question.remote.wordsModify)
                    return Outcome.Replaced
                }
                else -> throw SyncException.Stopped()
            }
        // The server may have closed the connection while the user was thinking.
        connect()
        return merge(files, remote, side, question)
    }

    /**
     * Takes the words of one side and the answers of both, and gives the result to each side that
     * does not have it yet.
     */
    private fun merge(files: Copies, remote: Stamp, side: Side, question: Question?): Outcome {
        // Other devices only compare the times. They would bring back the remote words.
        val renew = question is Question.Restored && side == Side.LOCAL
        val out = files.mergedCopy
        val merged: Merged = local {
            format.merge(files.localCopy, files.remoteCopy, out, side, renew)
        }
        val stamp = local { format.inspect(out) }
        if (stamp == null || stamp.wordsModify != merged.wordsModify || stamp.count == null) {
            throw SyncException.Local(IllegalStateException("merge"))
        }
        val words = side.takeIf { files.local.wordsModify != remote.wordsModify }
        // Answers only get more, so there is nothing to back up when the words stay.
        if (!merged.sameAsRemote) {
            // Without a question, the remote words are what this side had before.
            if (question != null && side == Side.LOCAL) backUp(files.remoteCopy)
            upload(out)
        }
        if (!merged.sameAsLocal) replaceLocal(files, out, words == Side.REMOTE)
        remember(merged.lastModify, merged.wordsModify)
        return Outcome.Merged(words, merged)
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
    private fun upload(file: File) {
        val temp = ".${task.name}"
        val content = local { file.readBytes() }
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

    private fun replaceLocal(files: Copies, new: File, backup: Boolean) {
        talk.step(Step.REPLACE)
        // After an upload, the next synchronization finds the answers of both sides again.
        if (!isUnchanged(files)) throw SyncException.LocalChanged()
        if (backup) backUp(files.localCopy)
        local { format.copy(new, task.file) }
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

    private fun remember(lastModify: Long, wordsModify: Long) {
        val location = task.config.location(task.name)
        // If this fails, the next synchronization asks more than necessary, but loses nothing.
        runCatching {
            State.update(task.state) {
                it.copy(synced = it.synced + (location to Synced(lastModify, wordsModify)))
            }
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
