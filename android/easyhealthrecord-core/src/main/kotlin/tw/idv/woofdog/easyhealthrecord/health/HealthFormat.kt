package tw.idv.woofdog.easyhealthrecord.health

import java.io.File
import tw.idv.woofdog.easyhealthrecord.health.copy as copyFile
import tw.idv.woofdog.easyhealthrecord.health.stamp as stampFile
import tw.idv.woofdog.sync.Format
import tw.idv.woofdog.sync.Stamp

/** The databases of Easy Health Record. */
object HealthFormat : Format {
    override val version = Database.VERSION

    override fun inspect(file: File): Stamp? {
        val info = probe(file) ?: return null
        val count =
            if (info.access == Access.TOO_NEW) null
            else {
                // Reading everything also proves that the file is not damaged.
                Database.open(file).use { it.all(Cancel()).count.toLong() }
            }
        return Stamp(info.version, info.lastModify, count)
    }

    override fun copy(from: File, to: File) = copyFile(from, to, overwrite = true)

    override fun stamp(file: File, lastModify: Long) = stampFile(file, lastModify)
}
