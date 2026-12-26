package tw.idv.woofdog.easycashaccount.ledger

import java.io.File
import tw.idv.woofdog.easycashaccount.ledger.copy as copyFile
import tw.idv.woofdog.easycashaccount.ledger.stamp as stampFile
import tw.idv.woofdog.sync.Format
import tw.idv.woofdog.sync.Stamp

/** The databases of Easy Cash Account. */
object LedgerFormat : Format {
    override val version = Database.VERSION

    override fun inspect(file: File): Stamp? {
        val info = probe(file) ?: return null
        val count =
            if (info.access == Access.TOO_NEW) null
            else {
                // Reading everything also proves that the file is not damaged.
                Database.open(file).use { it.transactions(Cancel()).size.toLong() }
            }
        return Stamp(info.version, info.lastModify, count)
    }

    override fun copy(from: File, to: File) = copyFile(from, to, overwrite = true)

    override fun stamp(file: File, lastModify: Long) = stampFile(file, lastModify)
}
