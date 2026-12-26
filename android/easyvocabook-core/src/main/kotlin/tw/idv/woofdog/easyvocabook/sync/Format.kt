package tw.idv.woofdog.easyvocabook.sync

import java.io.File
import tw.idv.woofdog.easyvocabook.vocab.Database
import tw.idv.woofdog.easyvocabook.vocab.Merged
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.Stamp
import tw.idv.woofdog.easyvocabook.vocab.copy as copyFile
import tw.idv.woofdog.easyvocabook.vocab.inspect as inspectFile
import tw.idv.woofdog.easyvocabook.vocab.merge as mergeFiles

/** The functions that know the file format. They may throw anything on failure. */
interface BookFormat {
    /** The newest version that this program can open. */
    val version: Long

    /** `null` when the file has another format. */
    fun inspect(file: File): Stamp?

    /** Copies a file that may be in use. */
    fun copy(from: File, to: File)

    /** See [tw.idv.woofdog.easyvocabook.vocab.merge]. */
    fun merge(local: File, remote: File, out: File, words: Side, renew: Boolean): Merged
}

/** The databases of Easy Vocabulary Book. */
object VocabFormat : BookFormat {
    override val version = Database.VERSION

    override fun inspect(file: File) = inspectFile(file)

    override fun copy(from: File, to: File) = copyFile(from, to, overwrite = true)

    override fun merge(local: File, remote: File, out: File, words: Side, renew: Boolean) =
        mergeFiles(local, remote, out, words, renew)
}
