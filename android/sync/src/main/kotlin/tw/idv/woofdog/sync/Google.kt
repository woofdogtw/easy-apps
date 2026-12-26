package tw.idv.woofdog.sync

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody

private const val API = "https://www.googleapis.com/drive/v3"
private const val UPLOAD = "https://www.googleapis.com/upload/drive/v3/files"
private const val FOLDER = "application/vnd.google-apps.folder"

private val JSON = "application/json; charset=utf-8".toMediaType()
private val BINARY = "application/octet-stream".toMediaType()

/** Google Drive. Several files in a folder can have the same name there. */
internal class Google(private val session: Session, private val folder: String) : Remote {
    /** The ID of the folder, once it is connected. */
    private var parent = ""

    /** The IDs of files that were uploaded just now. Searching may not find them yet. */
    private val uploaded = mutableMapOf<String, String>()

    /** The IDs of files whose content has been compared. */
    private val downloaded = mutableSetOf<String>()

    private val http
        get() = session.http

    private fun url(path: String) = http.url("$API/$path")

    /** The IDs of all files or folders with this name, in the given order. */
    private fun search(name: String, parent: String, kind: String, order: String): List<String> {
        fun quoted(text: String) = text.replace("\\", "\\\\").replace("'", "\\'")
        val query =
            "name = '${quoted(name)}' and '${quoted(parent)}' in parents and " +
                "mimeType $kind '$FOLDER' and trashed = false"
        val ids = mutableListOf<String>()
        var page: String? = null
        while (true) {
            val url =
                url("files")
                    .newBuilder()
                    .addQueryParameter("q", query)
                    .addQueryParameter("orderBy", order)
                    .addQueryParameter("fields", "nextPageToken,files(id)")
            page?.let { url.addQueryParameter("pageToken", it) }
            val found = http.ask(session.request(url.build()).build()).json()
            val files = found["files"] as? JsonArray ?: JsonArray(emptyList())
            files.mapNotNullTo(ids) { (it as? JsonObject)?.text("id")?.ifEmpty { null } }
            // Even an empty page may have a next one.
            page = found.text("nextPageToken").ifEmpty { null } ?: return ids
        }
    }

    /** The newest comes first. It is the valid one if an old one could not be removed. */
    private fun files(name: String): List<String> {
        val ids = search(name, parent, "!=", "modifiedTime desc").toMutableList()
        uploaded[name]?.let {
            ids.remove(it)
            ids.add(0, it)
        }
        return ids
    }

    /** For ever, so it must not be a file that nobody has looked at. */
    private fun delete(id: String) {
        val reply = http.ask(session.request(url("files/$id")).delete().build())
        if (reply.status != 404) reply.success()
    }

    private fun change(id: String, change: JsonObject) {
        val body = change.toString().toRequestBody(JSON)
        http.ask(session.request(url("files/$id")).patch(body).build()).success()
    }

    override fun connect() {
        session.connect()
        var parent = "root"
        for (name in folders(folder)) {
            val found = search(name, parent, "=", "createdTime")
            parent =
                when (found.size) {
                    0 -> throw SyncException.Folder()
                    1 -> found[0]
                    else -> throw SyncException.SeveralFolders(name)
                }
        }
        this.parent = parent
    }

    override fun trust(fingerprint: String) {}

    override fun download(name: String): ByteArray? {
        val id = uploaded[name] ?: files(name).firstOrNull() ?: return null
        val url = url("files/$id").newBuilder().addQueryParameter("alt", "media").build()
        val reply = http.transfer(session.request(url).build())
        if (reply.status == 404) return null
        val content = reply.success().body
        downloaded += id
        return content
    }

    /** Makes a new file. The short way to upload is limited to 5 MB. */
    override fun upload(name: String, content: ByteArray) {
        val url =
            http
                .url(UPLOAD)
                .newBuilder()
                .addQueryParameter("uploadType", "resumable")
                .addQueryParameter("fields", "id")
                .build()
        val metadata = buildJsonObject {
            put("name", name)
            putJsonArray("parents") { add(JsonPrimitive(parent)) }
        }
        val request =
            session
                .request(url)
                .header("X-Upload-Content-Type", "application/octet-stream")
                .header("X-Upload-Content-Length", content.size.toString())
                .post(metadata.toString().toRequestBody(JSON))
                .build()
        val reply = http.ask(request).success()
        val place = reply.location ?: throw SyncException.Refused("no address for the upload")
        // The address itself is the permission to upload.
        val upload = Request.Builder().url(place).put(content.toRequestBody(BINARY)).build()
        val item = http.transfer(upload).json()
        uploaded[name] = item.text("id")
    }

    override fun remove(name: String) {
        for (id in files(name)) delete(id)
        uploaded.remove(name)
    }

    override fun replace(from: String, to: String) {
        val new =
            files(from).firstOrNull()
                ?: throw SyncException.Refused("the uploaded file has disappeared")
        val old = files(to)
        change(new, buildJsonObject { put("name", to) })
        uploaded.remove(from)
        uploaded[to] = new
        // Others with the same name may have something that the user still needs. They get another
        // name, because older programs also find files in the trash and would compare them.
        val trash = buildJsonObject {
            put("name", oldName(to))
            put("trashed", true)
        }
        for (id in old) {
            // The new file is there already, and it is the one that counts.
            try {
                if (id in downloaded) delete(id) else change(id, trash)
            } catch (_: SyncException) {}
        }
    }

    override fun close() {}

    override fun abort() = http.abort()

    companion object {
        /** Who has logged in. */
        fun account(http: Http, token: String): Account {
            val url =
                http
                    .url("$API/about")
                    .newBuilder()
                    .addQueryParameter("fields", "user(permissionId,displayName,emailAddress)")
                    .build()
            val request = Request.Builder().url(url).header("Authorization", "Bearer $token")
            val user = http.ask(request.build()).json().obj("user")
            val name = user.text("emailAddress").ifEmpty { user.text("displayName") }
            return Account(user.text("permissionId"), name)
        }
    }
}
