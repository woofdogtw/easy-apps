// Where files are kept, and the settings of the user. Section 2 of
// doc/easyvocabook/rust-spec.md describes the same for the desktop version.
package tw.idv.woofdog.easyvocabook

import android.content.Context
import java.io.File
import java.io.IOException
import org.json.JSONObject
import tw.idv.woofdog.easyvocabook.vocab.Kinds

class Paths(context: Context) {
    /** Where the old version kept the databases, so that they stay where they are. */
    val databases = File(context.dataDir, "databases")
    /** Files that were replaced by a synchronization. */
    val backups = File(context.filesDir, "backups")
    val syncState = File(context.filesDir, "sync-state.json")
    /** The copies of a synchronization, until it is done. */
    val temp = File(context.cacheDir, "sync")
    /** The private keys for SFTP that the user has chosen, copied here. */
    val keys = File(context.filesDir, "keys")
    val settings = File(context.filesDir, "settings.json")
}

/** The colors of the program. */
enum class Appearance(val id: String) {
    /** Those of the system, also when they change. */
    SYSTEM("system"),
    LIGHT("light"),
    DARK("dark");

    companion object {
        fun of(id: String?): Appearance = entries.firstOrNull { it.id == id } ?: SYSTEM
    }
}

/**
 * The language is not here: Android keeps it for each app, and shows it in the system settings too.
 */
data class Settings(
    val appearance: Appearance = Appearance.SYSTEM,
    /** The synchronization, as the desktop version writes it. */
    val sync: JSONObject = JSONObject(),
    /** The kinds of questions of the practice, in every book. */
    val questions: Kinds = Kinds(),
    /** A new word is followed by another one. */
    val keepAdding: Boolean = true,
) {
    fun save(paths: Paths) {
        val kinds =
            JSONObject()
                .put("write", questions.write)
                .put("choose", questions.choose)
                .put("pair", questions.pair)
        val json =
            JSONObject()
                .put("appearance", appearance.id)
                .put("sync", sync)
                .put("questions", kinds)
                .put("keep_adding", keepAdding)
        writeAtomically(paths.settings, json.toString(2))
    }

    companion object {
        /** Missing or damaged settings are replaced by the defaults. */
        fun load(paths: Paths): Settings {
            val json =
                try {
                    JSONObject(paths.settings.readText())
                } catch (_: Exception) {
                    return Settings()
                }
            return Settings(
                appearance = Appearance.of(json.optString("appearance")),
                sync = json.optJSONObject("sync") ?: JSONObject(),
                questions =
                    json.optJSONObject("questions")?.let {
                        Kinds(
                            it.optBoolean("write", true),
                            it.optBoolean("choose", true),
                            it.optBoolean("pair", true),
                        )
                    } ?: Kinds(),
                keepAdding = json.optBoolean("keep_adding", true),
            )
        }
    }
}

/** Nothing is left half written, even if the program stops in the middle. */
fun writeAtomically(file: File, text: String) = writeAtomically(file, text.toByteArray())

fun writeAtomically(file: File, bytes: ByteArray) {
    val folder = file.absoluteFile.parentFile ?: throw IOException("no folder for $file")
    folder.mkdirs()
    val temp = File.createTempFile(".${file.name}-", null, folder)
    try {
        temp.outputStream().use {
            it.write(bytes)
            it.fd.sync()
        }
        if (!temp.renameTo(file)) throw IOException("cannot replace $file")
    } finally {
        temp.delete()
    }
}
