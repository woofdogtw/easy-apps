package tw.idv.woofdog.sync

/** What has to be known about a file to compare it with the one on the other side. */
data class Stamp(
    val version: Long,
    /** Unix time of the last change. */
    val lastModify: Long,
    /** The number of entries, unless the format is too new to read them. */
    val count: Long?,
) {
    /** A new file that has never been changed. Nothing is lost when it is replaced. */
    internal val isBlank
        get() = lastModify == 0L && count == 0L
}

/** What only the user can decide. Nothing has been changed when it is asked. */
sealed interface Question {
    /** Both sides have changed. The newer one will replace the other. */
    data class Conflict(val local: Stamp, val remote: Stamp) : Question

    /**
     * Only the local file has changed, but it is older: probably an old backup was restored. Or it
     * has lost all entries: probably it was made again.
     */
    data class Restored(val local: Stamp, val remote: Stamp) : Question

    /** This program will not be able to open the remote file. */
    data class NewerFormat(
        val remote: Stamp,
        /** The local file has changes that the remote one does not have. */
        val localChanged: Boolean,
    ) : Question
}

internal sealed interface Action {
    data object Nothing : Action

    /** There is nothing to download, and nothing that is worth an upload. */
    data object Missing : Action

    data object Upload : Action

    data object Download : Action

    data class Ask(val question: Question) : Action
}

/**
 * [synced] is the time of the last change when both sides were the same, if that is known.
 * [supported] is the newest version that this program can open.
 */
internal fun decide(local: Stamp, remote: Stamp?, synced: Long?, supported: Long): Action {
    // The user expects to get a file, so the name or the folder is probably wrong. An empty file
    // there would only hide that.
    if (remote == null) return if (local.isBlank) Action.Missing else Action.Upload
    if (remote.version > supported) {
        val changed = synced != local.lastModify && !local.isBlank
        return Action.Ask(Question.NewerFormat(remote, changed))
    }
    if (local.lastModify == remote.lastModify) return Action.Nothing
    if (local.isBlank) return Action.Download
    if (remote.isBlank) return Action.Upload
    val isEmptied = local.count == 0L && remote.count != 0L
    val localChanged = synced != local.lastModify
    val remoteChanged = synced != remote.lastModify
    return when {
        !localChanged -> Action.Download
        !remoteChanged && local.lastModify > remote.lastModify && !isEmptied -> Action.Upload
        !remoteChanged -> Action.Ask(Question.Restored(local, remote))
        else -> Action.Ask(Question.Conflict(local, remote))
    }
}
