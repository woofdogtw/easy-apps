// Merging the two sides of a synchronization, see chapter 10 of `doc/easyvocabook/rust-spec.md`.
//
// The words come from one side as a whole. The answers of both sides are kept.
package tw.idv.woofdog.easyvocabook.vocab

import androidx.sqlite.execSQL
import java.io.File
import tw.idv.woofdog.easyvocabook.vocab.copy as copyFile

enum class Side {
    LOCAL,
    REMOTE,
}

/** What has to be known about a book to compare it with the one on the other side. */
data class Stamp(
    val version: Long,
    val language: Language,
    val lastModify: Long,
    val wordsModify: Long,
    /** The number of words, unless the format is too new to read them. */
    val count: Long?,
) {
    /** A new book that has never been changed. Nothing is lost when it is replaced. */
    val isBlank
        get() = lastModify == 0L && count == 0L
}

sealed interface Decision {
    /** Both sides are the same. */
    data object Nothing : Decision

    /** Only the answers may be different. */
    data object Practice : Decision

    data class Words(val side: Side) : Decision

    /** The words of both sides have changed. The newer ones will replace the others. */
    data object AskNewer : Decision

    /**
     * Only the local words have changed, but they are older: probably an old backup was restored.
     * Or all of them are gone: probably the book was made again.
     */
    data object AskRestored : Decision
}

/** [synced] is `words_modify` when both sides were the same, if that is known. */
fun decide(local: Stamp, remote: Stamp, synced: Long?): Decision {
    if (local.lastModify == remote.lastModify) return Decision.Nothing
    if (local.wordsModify == remote.wordsModify) return Decision.Practice
    if (local.isBlank) return Decision.Words(Side.REMOTE)
    if (remote.isBlank) return Decision.Words(Side.LOCAL)
    val isEmptied = local.count == 0L && remote.count != 0L
    val localChanged = synced != local.wordsModify
    val remoteChanged = synced != remote.wordsModify
    return when {
        !localChanged -> Decision.Words(Side.REMOTE)
        !remoteChanged && local.wordsModify > remote.wordsModify && !isEmptied ->
            Decision.Words(Side.LOCAL)
        !remoteChanged -> Decision.AskRestored
        else -> Decision.AskNewer
    }
}

/** How the merged book differs from both sides. */
data class Merged(
    /** Whether that side already has the merged content. */
    val sameAsLocal: Boolean,
    val sameAsRemote: Boolean,
    val lastModify: Long,
    val wordsModify: Long,
    /** Questions that only the local side had, and so on. */
    val fromLocal: Int,
    val fromRemote: Int,
)

/**
 * Writes the merged book to [out], which must not exist. If it is the same as one side, it is a
 * copy of that file, with its times.
 *
 * [renew] makes the words count as changed now. That is needed when older words win, or other
 * devices would not notice. No other code may modify the files meanwhile.
 */
fun merge(local: File, remote: File, out: File, words: Side, renew: Boolean): Merged = vocab {
    val localInfo = info(local)
    val remoteInfo = info(remote)
    if (localInfo.language != remoteInfo.language) throw VocabException.OtherLanguage()
    val (from, fromInfo) =
        when (words) {
            Side.LOCAL -> local to localInfo
            Side.REMOTE -> remote to remoteInfo
        }
    copyFile(from, out, overwrite = false)
    val clear = maxOf(localInfo.practiceClear, remoteInfo.practiceClear)
    var merged: Merged
    var unchanged: File? = null
    connect(out).use { conn ->
        conn.execute("ATTACH ? AS local", local.path)
        conn.execute("ATTACH ? AS remote", remote.path)
        conn.execSQL("BEGIN")
        try {
            for (side in listOf("local", "remote")) {
                conn.execute(
                    "INSERT OR IGNORE INTO main.practice SELECT * FROM $side.practice " +
                        "WHERE time > ? AND word_id IN (SELECT id FROM main.words)",
                    clear.value,
                )
            }
            conn.execute("DELETE FROM main.practice WHERE time <= ?", clear.value)
            fun isSame(side: String, info: Info): Boolean {
                val sameLog =
                    conn.long(
                        "SELECT NOT EXISTS(SELECT * FROM main.practice " +
                            "EXCEPT SELECT * FROM $side.practice) " +
                            "AND NOT EXISTS(SELECT * FROM $side.practice " +
                            "EXCEPT SELECT * FROM main.practice)",
                    ) != 0L
                val sameWords = !renew && info.wordsModify == fromInfo.wordsModify
                return sameWords && sameLog && info.practiceClear == clear
            }
            // What one side has got from the other.
            fun missing(side: String): Int =
                conn
                    .long(
                        "SELECT COUNT(*) FROM (SELECT word_id, time FROM main.practice " +
                            "EXCEPT SELECT word_id, time FROM $side.practice)",
                    )
                    .toInt()
            merged =
                Merged(
                    sameAsLocal = isSame("local", localInfo),
                    sameAsRemote = isSame("remote", remoteInfo),
                    lastModify = maxOf(localInfo.lastModify, remoteInfo.lastModify) + 1,
                    wordsModify = fromInfo.wordsModify,
                    fromLocal = missing("remote"),
                    fromRemote = missing("local"),
                )
            val same =
                when {
                    merged.sameAsRemote -> remote to remoteInfo
                    merged.sameAsLocal -> local to localInfo
                    else -> null
                }
            if (same != null) {
                merged = merged.copy(lastModify = same.second.lastModify)
                unchanged = same.first
            } else {
                val lastModify = maxOf(merged.lastModify, now())
                merged =
                    merged.copy(
                        lastModify = lastModify,
                        wordsModify = if (renew) lastModify else merged.wordsModify,
                    )
                conn.execute(
                    "UPDATE main.db_info SET last_modify = ?, words_modify = ?, " +
                        "practice_clear = ?",
                    merged.lastModify,
                    merged.wordsModify,
                    clear.value,
                )
                conn.execSQL("COMMIT")
            }
        } finally {
            if (conn.inTransaction()) conn.execSQL("ROLLBACK")
        }
    }
    unchanged?.let { copyFile(it, out, overwrite = true) }
    merged
}

private fun info(file: File): Info = Database.open(file).use { it.info }

/** `null` when the file is not a book. Reading everything also proves that it is not damaged. */
fun inspect(file: File): Stamp? {
    val info = probe(file) ?: return null
    val count =
        when (info.access) {
            Access.TOO_NEW -> null
            Access.READ_WRITE -> Database.open(file).use { it.words(Cancel()).size.toLong() }
        }
    return Stamp(info.version, info.language, info.lastModify, info.wordsModify, count)
}
