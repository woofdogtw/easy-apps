// What has to be done with both sides. How books are compared is up to `vocab/Merge.kt`.
package tw.idv.woofdog.easyvocabook.sync

import tw.idv.woofdog.easyvocabook.vocab.Decision
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.Stamp
import tw.idv.woofdog.easyvocabook.vocab.decide as decideWords

/** The times of both sides when they were last the same. */
data class Synced(val lastModify: Long, val wordsModify: Long)

/** What only the user can decide. Nothing has been changed when it is asked. */
sealed interface Question {
    /** The words of both sides have changed. The newer ones will replace the others. */
    data class Conflict(val local: Stamp, val remote: Stamp) : Question

    /**
     * Only the local words have changed, but they are older: probably an old backup was restored.
     * Or all of them are gone: probably the file was made again.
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

    /** There is no remote file yet. */
    data object Create : Action

    /** Takes the words of that side, and the answers of both. */
    data class Merge(val side: Side) : Action

    /** Two different books have the same file name. */
    data object OtherLanguage : Action

    data class Ask(val question: Question) : Action
}

/** [supported] is the newest version that this program can open. */
internal fun decide(local: Stamp, remote: Stamp?, synced: Synced?, supported: Long): Action {
    // The user expects to get a file, so the name or the folder is probably wrong. An empty file
    // there would only hide that.
    if (remote == null) return if (local.isBlank) Action.Missing else Action.Create
    if (remote.version > supported) {
        val isKnown = synced?.lastModify == local.lastModify
        return Action.Ask(Question.NewerFormat(remote, !isKnown && !local.isBlank))
    }
    if (local.language != remote.language) return Action.OtherLanguage
    return when (val decision = decideWords(local, remote, synced?.wordsModify)) {
        Decision.Nothing -> Action.Nothing
        Decision.Practice -> Action.Merge(Side.LOCAL)
        is Decision.Words -> Action.Merge(decision.side)
        Decision.AskNewer -> Action.Ask(Question.Conflict(local, remote))
        Decision.AskRestored -> Action.Ask(Question.Restored(local, remote))
    }
}
