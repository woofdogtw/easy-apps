package tw.idv.woofdog.sync

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody

private const val DRIVE = "https://graph.microsoft.com/v1.0/me/drive"
private const val CONFLICT = "@microsoft.graph.conflictBehavior"

private val JSON = "application/json; charset=utf-8".toMediaType()
private val BINARY = "application/octet-stream".toMediaType()

/** The personal OneDrive, through Microsoft Graph. */
internal class OneDrive(private val session: Session, private val folder: String) : Remote {
    private val http
        get() = session.http

    /**
     * The address of a file, or of the folder itself if the name is empty. Files are found by their
     * path, which stands between two colons.
     */
    private fun url(name: String, action: String = ""): HttpUrl {
        val path = folders(folder) + listOfNotNull(name.ifEmpty { null })
        val url = http.url(DRIVE).newBuilder()
        if (path.isEmpty()) return url.addPathSegment("root").build()
        url.addPathSegment("root:")
        for (segment in path.dropLast(1)) url.addPathSegment(segment)
        url.addPathSegment("${path.last()}:")
        if (action.isNotEmpty()) url.addPathSegment(action)
        return url.build()
    }

    /** Returns the name that the file has afterwards. */
    private fun rename(from: String, to: String, conflict: String): String? {
        val url = url(from).newBuilder().addQueryParameter(CONFLICT, conflict).build()
        val body = buildJsonObject { put("name", to) }.toString().toRequestBody(JSON)
        val reply = http.ask(session.request(url).patch(body).build())
        if (reply.status == 409) return null
        return reply.json().text("name").ifEmpty { null }
    }

    override fun connect() {
        session.connect()
        val reply = http.ask(session.request(url("")).build())
        if (reply.status == 404) throw SyncException.Folder()
        if (reply.json()["folder"] !is JsonObject) throw SyncException.Folder()
    }

    override fun trust(fingerprint: String) {}

    override fun download(name: String): ByteArray? {
        val reply = http.transfer(session.request(url(name, "content")).build())
        if (reply.status == 404) return null
        return reply.success().body
    }

    /** Up to 250 MB. */
    override fun upload(name: String, content: ByteArray) {
        val request = session.request(url(name, "content")).put(content.toRequestBody(BINARY))
        http.transfer(request.build()).success()
    }

    /** Into the recycle bin. Files are found by their path, so it does not matter what is there. */
    override fun remove(name: String) {
        val reply = http.ask(session.request(url(name)).delete().build())
        if (reply.status != 404) reply.success()
    }

    override fun replace(from: String, to: String) {
        // It is not documented whether renaming can replace a file. So this looks at what has
        // become of it: the service may also have refused, or chosen another name.
        val renamed = rename(from, to, "replace")
        if (renamed == to) return
        val current = renamed ?: from
        remove(to)
        rename(current, to, "fail") ?: throw SyncException.Refused("$to exists already")
    }

    override fun close() {}

    override fun abort() = http.abort()

    companion object {
        /** Who has logged in. There is one drive for each account. */
        fun account(http: Http, token: String): Account {
            val url = http.url(DRIVE).newBuilder().addQueryParameter("\$select", "id,owner").build()
            val request = Request.Builder().url(url).header("Authorization", "Bearer $token")
            val drive = http.ask(request.build()).json()
            val id = drive.text("id")
            val user = drive.obj("owner").obj("user")
            val name = user.text("email").ifEmpty { user.text("displayName") }.ifEmpty { id }
            return Account(id, name)
        }
    }
}
