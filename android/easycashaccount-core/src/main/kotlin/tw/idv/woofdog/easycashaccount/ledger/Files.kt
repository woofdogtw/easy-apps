// Database files: listing, name checks, rename, delete, backup and restore.
package tw.idv.woofdog.easycashaccount.ledger

import java.io.File
import java.io.FileOutputStream
import java.nio.file.FileAlreadyExistsException
import java.nio.file.Files
import java.nio.file.StandardCopyOption

private const val EXTENSION = ".db"

/** File systems allow 255 bytes; some are kept for the prefix of temporary files. */
private const val MAX_NAME_BYTES = 240

enum class NameError {
    EMPTY,

    /** Contains `\ / : * ? " < > |` or a control character, or starts with `.`. */
    FORBIDDEN,

    /** A device name reserved by Windows, such as `CON`. */
    RESERVED,
    TOO_LONG,
}

/**
 * Checks a file name entered by the user and adds `.db` when it is missing. The rules are the same
 * on every platform, so that files can be synchronized between them.
 */
fun fileName(input: String): String {
    val text = input.trim()
    val stem =
        if (text.endsWith(EXTENSION, ignoreCase = true)) {
            text.dropLast(EXTENSION.length)
        } else {
            text
        }
    fun fail(error: NameError): Nothing = throw LedgerException.FileName(error)
    if (stem.isEmpty()) fail(NameError.EMPTY)
    if (stem.startsWith('.') || stem.any { it.isISOControl() || it in "\\/:*?\"<>|" }) {
        fail(NameError.FORBIDDEN)
    }
    // Windows rejects `CON.db` and `con.backup.db` too.
    val device = stem.substringBefore('.').trimEnd().uppercase(java.util.Locale.ROOT)
    val numbered =
        device.length == 4 &&
            (device.startsWith("COM") || device.startsWith("LPT")) &&
            device[3] in '1'..'9'
    if (device in setOf("CON", "PRN", "AUX", "NUL") || numbered) fail(NameError.RESERVED)
    val name = if (stem.length == text.length) text + EXTENSION else text
    if (name.toByteArray(Charsets.UTF_8).size > MAX_NAME_BYTES) fail(NameError.TOO_LONG)
    return name
}

data class DbFile(val file: File, val name: String, val info: Info)

data class Listing(
    /** Sorted by file name. */
    val files: List<DbFile>,
    /**
     * Files that could not be read, for example damaged or locked ones. Databases of other programs
     * are skipped silently.
     */
    val failed: List<Pair<String, LedgerException>>,
)

/** Reads all databases of a folder. [progress] gets the number of files read and the total. */
fun list(folder: File, progress: (Int, Int) -> Unit = { _, _ -> }): Listing {
    val names = names(folder)
    val files = ArrayList<DbFile>()
    val failed = ArrayList<Pair<String, LedgerException>>()
    names.forEachIndexed { i, name ->
        progress(i, names.size)
        val file = File(folder, name)
        try {
            probe(file)?.let { files.add(DbFile(file, name, it)) }
        } catch (e: LedgerException) {
            failed.add(name to e)
        }
    }
    progress(names.size, names.size)
    return Listing(files, failed)
}

/**
 * The `.db` files of a folder, without temporary files (leading `.`). A missing folder is empty.
 */
private fun names(folder: File): List<String> {
    val entries = folder.listFiles() ?: return emptyList()
    return entries
        .filter { f ->
            val n = f.name
            n.lowercase().endsWith(EXTENSION) && !n.startsWith('.') && f.isFile
        }
        .map { it.name }
        .sortedWith(compareBy<String> { it.lowercase() }.thenBy { it })
}

/**
 * Whether the folder has this file name. Case-insensitive, because Windows is and the file may be
 * synchronized to it.
 */
fun exists(folder: File, name: String): Boolean =
    names(folder).any { it.lowercase() == name.lowercase() }

/** Renames and returns the new file. [name] must come from [fileName]. */
fun rename(file: File, name: String): File = ledger {
    val folder = file.absoluteFile.parentFile ?: throw LedgerException.NotFound()
    val onlyCase = file.name.lowercase() == name.lowercase()
    if (!onlyCase && exists(folder, name)) throw LedgerException.FileExists()
    // Let SQLite handle a journal left by a crash first: it is matched by file name.
    probe(file)
    val to = File(folder, name)
    Files.move(file.toPath(), to.toPath())
    to
}

fun delete(file: File): Unit = ledger {
    Files.delete(file.toPath())
    // A journal left behind would be applied to a later file of the same name.
    removeJournals(file)
}

/**
 * Copies a database unchanged, for both backup and restore.
 *
 * It writes a temporary file in the target folder and renames it, so a failure neither leaves an
 * incomplete file nor damages the existing one. No other code may modify the source meanwhile.
 */
fun copy(from: File, to: File, overwrite: Boolean): Unit = ledger {
    if (to.exists() && from.canonicalFile == to.canonicalFile) throw LedgerException.SameFile()
    probe(from) ?: throw LedgerException.NotLedger()
    val folder = to.absoluteFile.parentFile ?: throw LedgerException.NotFound()
    val temp = Files.createTempFile(folder.toPath(), ".copy-", "").toFile()
    try {
        FileOutputStream(temp).use { out ->
            from.inputStream().use { it.copyTo(out) }
            out.fd.sync()
        }
        persist(temp, to, overwrite)
    } finally {
        temp.delete()
    }
}

/** Gives a temporary file its final name. */
internal fun persist(temp: File, to: File, overwrite: Boolean) {
    try {
        if (overwrite) {
            Files.move(
                temp.toPath(),
                to.toPath(),
                StandardCopyOption.REPLACE_EXISTING,
                StandardCopyOption.ATOMIC_MOVE,
            )
        } else {
            Files.move(temp.toPath(), to.toPath())
        }
    } catch (_: FileAlreadyExistsException) {
        throw LedgerException.FileExists()
    }
}

internal fun removeWithJournal(file: File) {
    file.delete()
    removeJournals(file)
}

private fun removeJournals(file: File) {
    for (suffix in listOf("-journal", "-wal", "-shm")) File(file.path + suffix).delete()
}
