// Backup, restore and CSV export: everything that goes through the file screens of the system.
// The databases themselves stay in the folder of the program.
package tw.idv.woofdog.easyhealthrecord

import android.content.IntentSender
import android.net.Uri
import android.provider.OpenableColumns
import androidx.documentfile.provider.DocumentFile
import java.io.File
import tw.idv.woofdog.easyhealthrecord.health.CsvLabels
import tw.idv.woofdog.easyhealthrecord.health.DbFile
import tw.idv.woofdog.easyhealthrecord.health.HealthException
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.copy
import tw.idv.woofdog.easyhealthrecord.health.fileName
import tw.idv.woofdog.easyhealthrecord.health.writeCsv

/** A file screen of the system that the screen has to open. */
sealed interface Request {
    class BackupOne(val file: DbFile) : Request

    class BackupMany(val files: List<DbFile>) : Request

    data object Restore : Request

    /** The private key for SFTP. */
    data object Key : Request

    /** The screens of the system for the login to Google, which return with [next]. */
    class Authorize(val sender: IntentSender, val next: Next?) : Request

    class ExportCsv(val kind: Kind, val name: String) : Request
}

/** What the copies of a backup or restore came to. */
private class Outcome<T> {
    var copied = 0
    val replaced = ArrayList<File>()
    val existing = ArrayList<T>()
    val failed = ArrayList<Pair<String, Throwable>>()
}

private const val DATABASE_TYPE = "application/octet-stream"

fun AppModel.backup() {
    val files = pickedFiles()
    request =
        when (files.size) {
            0 -> null
            1 -> Request.BackupOne(files[0])
            else -> Request.BackupMany(files)
        }
}

/** The system has already asked about an existing file. */
fun AppModel.backupTo(uri: Uri, file: DbFile) {
    val resolver = getApplication<android.app.Application>().contentResolver
    background({
        val out = resolver.openOutputStream(uri, "wt") ?: throw HealthException.NotFound()
        out.use { file.file.inputStream().use { input -> input.copyTo(it) } }
    }) {
        say(txt(R.string.file_backed_up, "count" to 1))
        picked = null
    }
}

fun AppModel.backupInto(tree: Uri, files: List<DbFile>, overwrite: Boolean = false) {
    val app = getApplication<android.app.Application>()
    background({
        val folder = DocumentFile.fromTreeUri(app, tree) ?: throw HealthException.NotFound()
        val outcome = Outcome<DbFile>()
        for (file in files) {
            try {
                val existing = folder.findFile(file.name)
                if (existing != null && !overwrite) {
                    outcome.existing.add(file)
                    continue
                }
                val target =
                    existing
                        ?: folder.createFile(DATABASE_TYPE, file.name)
                        ?: throw HealthException.NotFound()
                val out =
                    app.contentResolver.openOutputStream(target.uri, "wt")
                        ?: throw HealthException.NotFound()
                out.use { file.file.inputStream().use { input -> input.copyTo(it) } }
                outcome.copied++
            } catch (e: Exception) {
                outcome.failed.add(file.name to e)
            }
        }
        outcome
    }) { outcome ->
        report(outcome, R.string.file_backed_up)
        if (outcome.copied > 0) picked = null
        if (outcome.existing.isNotEmpty()) {
            form =
                OverwriteForm(outcome.existing.map { it.name }) {
                    backupInto(tree, outcome.existing, true)
                }
        }
    }
}

fun AppModel.restoreFrom(uris: List<Uri>, overwrite: Boolean = false) {
    val app = getApplication<android.app.Application>()
    val folder = paths.databases
    val rows = files.orEmpty()
    background({
        val outcome = Outcome<Uri>()
        for (uri in uris) {
            val shown = displayName(uri) ?: uri.lastPathSegment ?: uri.toString()
            val temp = File.createTempFile("restore-", ".db", app.cacheDir)
            try {
                // Use the case of the existing name, or there would be two files.
                val name = fileName(shown)
                val same = rows.firstOrNull { it.name.equals(name, ignoreCase = true) }?.name
                val target = File(folder, same ?: name)
                val input =
                    app.contentResolver.openInputStream(uri) ?: throw HealthException.NotFound()
                input.use { stream -> temp.outputStream().use { stream.copyTo(it) } }
                folder.mkdirs()
                copy(temp, target, overwrite)
                outcome.copied++
                outcome.replaced.add(target)
            } catch (_: HealthException.FileExists) {
                outcome.existing.add(uri)
            } catch (e: Exception) {
                outcome.failed.add(shown to e)
            } finally {
                temp.delete()
            }
        }
        outcome
    }) { outcome ->
        report(outcome, R.string.file_restored)
        if (outcome.copied > 0) {
            if (book?.file?.file in outcome.replaced) closeBook()
            reloadFiles()
        }
        if (outcome.existing.isNotEmpty()) {
            val names = outcome.existing.map { displayName(it) ?: it.toString() }
            form = OverwriteForm(names) { restoreFrom(outcome.existing, true) }
        }
    }
}

private fun <T> AppModel.report(outcome: Outcome<T>, done: Int) {
    for ((name, error) in outcome.failed) {
        say(txt(R.string.files_failed, "name" to name, "error" to errorTxt(error)))
    }
    if (outcome.copied > 0) say(txt(done, "count" to outcome.copied))
}

private fun AppModel.displayName(uri: Uri): String? {
    val resolver = getApplication<android.app.Application>().contentResolver
    return runCatching {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
    }
        .getOrNull()
}

/** Exports all records of the tab, regardless of the display range. */
fun AppModel.exportCsv() {
    val book = book ?: return
    val kind = book.list?.kind ?: return
    request = Request.ExportCsv(kind, "${book.file.name.removeSuffix(".db")}-${kind.key}.csv")
}

fun AppModel.exportCsvTo(uri: Uri, kind: Kind, labels: CsvLabels) {
    val records = book?.page(kind)?.content?.all ?: return
    val resolver = getApplication<android.app.Application>().contentResolver
    background({
        val out = resolver.openOutputStream(uri, "wt") ?: throw HealthException.NotFound()
        out.bufferedWriter().use { writeCsv(it, kind, records, labels) }
    }) {
        say(txt(R.string.file_exported))
    }
}
