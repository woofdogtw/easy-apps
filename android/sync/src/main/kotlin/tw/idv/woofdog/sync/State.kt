package tw.idv.woofdog.sync

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.longOrNull

/** What has to be remembered between two synchronizations, in the format of the desktop version. */
data class State(
    /** The time of the last change of each location when both sides were last the same. */
    val synced: Map<String, Long> = emptyMap(),
    /** The fingerprint of each server that the user trusts. */
    val trusted: Map<String, String> = emptyMap(),
) {
    companion object {
        /** Synchronizations in the background and in the window may change it at the same time. */
        private val lock = Any()

        fun load(file: File): State {
            val json = readJson(file) as? JsonObject ?: return State()
            val synced =
                json.obj("synced").mapNotNull { (k, v) ->
                    (v as? JsonPrimitive)?.longOrNull?.let { k to it }
                }
            val trusted =
                json.obj("trusted").mapNotNull { (k, v) ->
                    (v as? JsonPrimitive)?.takeIf { it.isString }?.let { k to it.content }
                }
            return State(synced.toMap(), trusted.toMap())
        }

        fun update(file: File, change: (State) -> State) =
            synchronized(lock) {
                val state = change(load(file))
                val json = buildJsonObject {
                    put("synced", JsonObject(state.synced.mapValues { JsonPrimitive(it.value) }))
                    put("trusted", JsonObject(state.trusted.mapValues { JsonPrimitive(it.value) }))
                }
                writeJson(file, json)
            }
    }
}

private val json = Json { prettyPrint = true }

/** `null` when the file is missing or damaged. */
fun readJson(file: File): JsonElement? =
    try {
        Json.parseToJsonElement(file.readText())
    } catch (_: Exception) {
        null
    }

/** Replaces the whole file at once. */
fun writeJson(file: File, value: JsonElement) {
    val folder = file.absoluteFile.parentFile
    folder.mkdirs()
    val temp = Files.createTempFile(folder.toPath(), ".json-", "").toFile()
    try {
        FileOutputStream(temp).use {
            it.write(json.encodeToString(JsonElement.serializer(), value).toByteArray())
            it.fd.sync()
        }
        Files.move(
            temp.toPath(),
            file.toPath(),
            StandardCopyOption.REPLACE_EXISTING,
            StandardCopyOption.ATOMIC_MOVE,
        )
    } finally {
        temp.delete()
    }
}
