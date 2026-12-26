package tw.idv.woofdog.easyvocabook.sync

import java.io.File
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.longOrNull
import tw.idv.woofdog.sync.readJson
import tw.idv.woofdog.sync.writeJson

/** What has to be remembered between two synchronizations, in the format of the desktop version. */
data class State(
    /** The times of each location when both sides were last the same. */
    val synced: Map<String, Synced> = emptyMap(),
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
                    val times = v as? JsonObject ?: return@mapNotNull null
                    val last = times.long("last_modify") ?: return@mapNotNull null
                    val words = times.long("words_modify") ?: return@mapNotNull null
                    k to Synced(last, words)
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
                val synced =
                    state.synced.mapValues { (_, s) ->
                        buildJsonObject {
                            put("last_modify", JsonPrimitive(s.lastModify))
                            put("words_modify", JsonPrimitive(s.wordsModify))
                        }
                    }
                val json = buildJsonObject {
                    put("synced", JsonObject(synced))
                    put("trusted", JsonObject(state.trusted.mapValues { JsonPrimitive(it.value) }))
                }
                writeJson(file, json)
            }
    }
}

private fun JsonObject.obj(name: String): JsonObject =
    this[name] as? JsonObject ?: JsonObject(emptyMap())

private fun JsonObject.long(name: String): Long? = (this[name] as? JsonPrimitive)?.longOrNull
