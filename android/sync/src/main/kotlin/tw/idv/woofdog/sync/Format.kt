package tw.idv.woofdog.sync

import java.io.File

/** The functions that know the file format. They may throw anything on failure. */
interface Format {
    /** The newest version that this program can open. */
    val version: Long

    /** `null` when the file has another format. */
    fun inspect(file: File): Stamp?

    /** Copies a file that may be in use. */
    fun copy(from: File, to: File)

    /** Sets the time of the last change. */
    fun stamp(file: File, lastModify: Long)
}
