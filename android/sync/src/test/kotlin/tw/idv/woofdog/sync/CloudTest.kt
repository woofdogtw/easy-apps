// Synchronizes with small imitations of Google Drive and OneDrive.
package tw.idv.woofdog.sync

import java.net.HttpURLConnection
import java.net.URI
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import okhttp3.HttpUrl.Companion.toHttpUrl
import okio.Buffer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private fun reply(code: Int, body: String = "", location: String? = null): MockResponse {
    val builder = MockResponse.Builder().code(code).body(Buffer().write(body.toByteArray()))
    location?.let { builder.addHeader("Location", it) }
    return builder.build()
}

private fun json(code: Int, body: JsonObject) = reply(code, body.toString())

private fun RecordedRequest.bytes(): ByteArray = body?.toByteArray() ?: ByteArray(0)

private fun RecordedRequest.json(): JsonObject =
    Json.parseToJsonElement(bytes().decodeToString()) as JsonObject

/** The token endpoint of both services. */
private class Tokens {
    @Volatile var refused = false
    var refreshToken = "r1"
    /** The next refresh token, which the service gives out instead of the current one. */
    var renewed: String? = null

    fun answer(request: RecordedRequest): MockResponse {
        val form = request.bytes().decodeToString()
        val known = "refresh_token=$refreshToken" in form || "code=$refreshToken" in form
        if (refused || !known) {
            return json(400, buildJsonObject { put("error", "invalid_grant") })
        }
        renewed?.let { refreshToken = it }
        return json(
            200,
            buildJsonObject {
                put("access_token", "a")
                put("refresh_token", refreshToken)
                put("scope", "$GOOGLE_SCOPE openid")
            },
        )
    }
}

private class Item(
    val id: String,
    var name: String,
    val parent: String,
    val folder: Boolean,
    var content: ByteArray = ByteArray(0),
    var trashed: Boolean = false,
    var modified: Int = 0,
)

/** What Google Drive does for this program. */
private class FakeGoogle(private val server: () -> MockWebServer) : Dispatcher() {
    val tokens = Tokens()
    val items = mutableListOf<Item>()
    private val uploads = mutableMapOf<String, JsonObject>()
    private var counter = 0

    fun add(name: String, parent: String = "root", folder: Boolean = true): String {
        counter += 1
        items += Item("id$counter", name, parent, folder, modified = counter)
        return "id$counter"
    }

    fun live(name: String) = items.filter { it.name == name && !it.trashed && !it.folder }

    @Synchronized
    override fun dispatch(request: RecordedRequest): MockResponse {
        val url = request.url
        val path = url.encodedPath
        if (path == "/oauth2.googleapis.com/token") return tokens.answer(request)
        if (request.headers["Authorization"] != "Bearer a" && !path.startsWith("/session/")) {
            return json(401, buildJsonObject { put("error", buildJsonObject { put("code", 401) }) })
        }
        val api = "/www.googleapis.com/drive/v3/files"
        return when {
            path == "/www.googleapis.com/drive/v3/about" ->
                json(
                    200,
                    buildJsonObject {
                        put(
                            "user",
                            buildJsonObject {
                                put("permissionId", "p1")
                                put("emailAddress", "me@example.com")
                            },
                        )
                    },
                )
            path == api && request.method == "GET" ->
                search(
                    url.queryParameter("q")!!,
                    url.queryParameter("orderBy")!!,
                    url.queryParameter("pageToken")?.toInt() ?: 0,
                )
            path == "/www.googleapis.com/upload/drive/v3/files" -> {
                counter += 1
                uploads["$counter"] = request.json()
                reply(200, location = server().url("/session/$counter").toString())
            }
            path.startsWith("/session/") -> {
                val metadata = uploads.remove(path.removePrefix("/session/"))!!
                val name = (metadata["name"] as JsonPrimitive).content
                val parent = metadata["parents"].toString().trim('[', ']', '"')
                val id = add(name, parent, folder = false)
                items.last().content = request.bytes()
                json(200, buildJsonObject { put("id", id) })
            }
            path.startsWith("$api/") -> {
                val item = items.find { it.id == path.removePrefix("$api/") } ?: return reply(404)
                when (request.method) {
                    "GET" -> reply(200).newBuilder().body(Buffer().write(item.content)).build()
                    "DELETE" -> {
                        items.remove(item)
                        reply(204)
                    }
                    else -> {
                        val change = request.json()
                        change["name"]?.let { item.name = (it as JsonPrimitive).content }
                        (change["trashed"] as? JsonPrimitive)?.booleanOrNull?.let {
                            item.trashed = it
                        }
                        counter += 1
                        item.modified = counter
                        json(200, buildJsonObject { put("id", item.id) })
                    }
                }
            }
            else -> reply(404)
        }
    }

    private fun search(query: String, order: String, page: Int): MockResponse {
        val match =
            Regex("""name = '(.*)' and '(.*)' in parents and mimeType (!?=) """).find(query)!!
        val (name, parent, kind) = match.destructured
        var found = items.filter {
            it.name == name && it.parent == parent && !it.trashed && it.folder == (kind == "=")
        }
        if (order == "modifiedTime desc") found = found.sortedByDescending { it.modified }
        // Pages of one, to see that all of them are read.
        return json(
            200,
            buildJsonObject {
                put(
                    "files",
                    buildJsonArray {
                        found.getOrNull(page)?.let { add(buildJsonObject { put("id", it.id) }) }
                    },
                )
                if (page + 1 < found.size) put("nextPageToken", "${page + 1}")
            },
        )
    }
}

/** What OneDrive does for this program: files are found by their path. */
private class FakeOneDrive : Dispatcher() {
    val tokens = Tokens()
    val folders = mutableSetOf("")
    val files = mutableMapOf<String, ByteArray>()

    @Synchronized
    override fun dispatch(request: RecordedRequest): MockResponse {
        val url = request.url
        if (url.encodedPath == "/login.microsoftonline.com/consumers/oauth2/v2.0/token") {
            return tokens.answer(request)
        }
        if (request.headers["Authorization"] != "Bearer a") {
            return json(
                401,
                buildJsonObject {
                    put("error", buildJsonObject { put("code", "InvalidAuthenticationToken") })
                },
            )
        }
        val segments = url.pathSegments.drop(4)
        if (segments == listOf("root")) return folder("")
        if (url.pathSegments.take(4) != listOf("graph.microsoft.com", "v1.0", "me", "drive")) {
            return reply(404)
        }
        if (segments.isEmpty()) {
            return json(
                200,
                buildJsonObject {
                    put("id", "d1")
                    put(
                        "owner",
                        buildJsonObject {
                            put("user", buildJsonObject { put("email", "me@example.com") })
                        },
                    )
                },
            )
        }
        val end = segments.indexOfLast { it.endsWith(":") }
        val path = (segments.subList(0, end + 1)).drop(1).joinToString("/").removeSuffix(":")
        val action = segments.getOrNull(end + 1)
        return when (request.method) {
            "GET" ->
                if (action == "content")
                    files[path]?.let { reply(200).newBuilder().body(Buffer().write(it)).build() }
                        ?: reply(404)
                else if (path in files)
                    json(200, buildJsonObject { put("name", path.substringAfterLast('/')) })
                else folder(path)
            "PUT" -> {
                files[path] = request.bytes()
                json(201, buildJsonObject { put("name", path) })
            }
            "DELETE" -> if (files.remove(path) != null) reply(204) else reply(404)
            else -> {
                val content = files[path] ?: return reply(404)
                val name = (request.json()["name"] as JsonPrimitive).content
                val target = (path.substringBeforeLast('/', "") + "/" + name).trimStart('/')
                val conflict = url.queryParameter("@microsoft.graph.conflictBehavior")
                if (target in files && conflict == "fail") return reply(409)
                files.remove(path)
                files[target] = content
                json(200, buildJsonObject { put("name", name) })
            }
        }
    }

    private fun folder(path: String) =
        if (path in folders) json(200, buildJsonObject { put("folder", buildJsonObject {}) })
        else reply(404)
}

class CloudTest {
    private val server = MockWebServer()
    private val s = TextSetup()

    @After
    fun clean() {
        server.close()
        s.close()
    }

    private fun address() = server.url("/").toString().trimEnd('/')

    /** The new tokens too. */
    private fun run(config: Config, secret: String = "r1"): Pair<Message.Done, List<String>> {
        val messages = LinkedBlockingQueue<Message>()
        Sync.start(s.task(config, secret)) { messages.put(it) }
        val secrets = mutableListOf<String>()
        while (true) {
            when (val message = messages.poll(60, TimeUnit.SECONDS) ?: error("no result")) {
                is Message.Done -> return message to secrets
                is Message.Secret -> secrets += message.token
                is Message.Progress -> {}
                else -> error("$message")
            }
        }
    }

    private fun expect(config: Config, outcome: Outcome) {
        val done = run(config).first
        assertEquals(done.error?.toString(), outcome, done.outcome)
    }

    @Test
    fun googleDrive() {
        val google = FakeGoogle { server }
        server.dispatcher = google
        server.start()
        val books = google.add("Books")
        google.add("Cash", books)
        val config =
            Config(Method.GOOGLE, google = Cloud(folder = "/Books/Cash/"), testServer = address())
        expect(config, Outcome.CREATED)
        expect(config, Outcome.SAME)
        s.write(s.local, 3, 1100)
        expect(config, Outcome.UPLOADED)
        // The old one is gone for ever, because it had been compared.
        assertEquals(1, google.live(NAME).size)
        assertTrue(google.items.none { it.trashed })

        // A file that somebody else put there, with the same name.
        val other = google.add(NAME, google.live(NAME)[0].parent, folder = false)
        val stranger = google.items.last()
        TextSetup().apply { write(local, 5, 1200) }.use { stranger.content = it.local.readBytes() }
        expect(config, Outcome.DOWNLOADED)
        assertEquals(5 to 1200L, content(s.local))
        s.write(s.local, 6, 1300)
        expect(config, Outcome.UPLOADED)
        assertEquals(1, google.live(NAME).size)
        assertTrue(google.items.none { it.id == other })

        val missing = run(config.copy(google = Cloud(folder = "Books/Nothing"))).first.error
        assertTrue(missing is SyncException.Folder)
        google.add("Books")
        val several = run(config).first.error
        assertEquals("Books", (several as SyncException.SeveralFolders).name)
        google.tokens.refused = true
        assertTrue(run(config).first.error is SyncException.LoggedOut)
    }

    @Test
    fun oneDrive() {
        val drive = FakeOneDrive()
        drive.folders += "Books"
        server.dispatcher = drive
        server.start()
        val config =
            Config(Method.ONE_DRIVE, onedrive = Cloud(folder = "Books"), testServer = address())
        drive.tokens.renewed = "r2"
        val (done, secrets) = run(config)
        assertEquals(done.error?.toString(), Outcome.CREATED, done.outcome)
        assertEquals(listOf("r2"), secrets)
        assertEquals(setOf("Books/$NAME"), drive.files.keys)
        drive.tokens.renewed = null
        assertEquals(Outcome.SAME, run(config, "r2").first.outcome)
        s.write(s.local, 3, 1100)
        assertEquals(Outcome.UPLOADED, run(config, "r2").first.outcome)
        assertEquals(setOf("Books/$NAME"), drive.files.keys)
        assertEquals(
            3 to 1100L,
            s.root
                .resolve("check.db")
                .also { it.writeBytes(drive.files["Books/$NAME"]!!) }
                .let(::content),
        )

        val missing = run(config.copy(onedrive = Cloud(folder = "Nothing")), "r2").first.error
        assertTrue(missing is SyncException.Folder)
        assertTrue(run(config, "r1").first.error is SyncException.LoggedOut)
    }

    @Test
    fun logsIn() {
        val google = FakeGoogle { server }
        server.dispatcher = google
        server.start()
        val config = Config(Method.GOOGLE, testServer = address())
        val redirect = "http://127.0.0.1:4000"
        val verifier = OAuth.random()
        val page = OAuth.page(config, Method.GOOGLE, redirect, "s", verifier)
        assertTrue(
            page,
            page.startsWith("${address()}/accounts.google.com/o/oauth2/v2/auth?client_id=test"),
        )
        assertTrue(page, "code_challenge_method=S256" in page && "access_type=offline" in page)
        // The imitation only knows the refresh token, so the code stands in for it.
        val tokens = google.tokens
        tokens.refreshToken = "c"
        val login =
            try {
                OAuth.finish(config, Method.GOOGLE, "c", redirect, verifier)
            } catch (e: SyncException) {
                throw AssertionError(e)
            }
        assertEquals(Login(Account("p1", "me@example.com"), "c"), login)
    }

    @Test
    fun logsInWithBrowser() {
        val google = FakeGoogle { server }
        server.dispatcher = google
        server.start()
        google.tokens.refreshToken = "c"
        val config = Config(Method.GOOGLE, testServer = address())
        val statuses = mutableListOf<Int>()
        val login =
            BrowserLogin(config, Method.GOOGLE, "Done").run { page ->
                val query = page.toHttpUrl()
                val redirect = query.queryParameter("redirect_uri")!!
                val state = query.queryParameter("state")!!
                // The browser asks for an icon, and other pages may try to log in.
                statuses += get("$redirect/favicon.ico").first
                statuses += get("$redirect/?code=x&state=other").first
                val (status, body) = get("$redirect/?code=c&state=$state")
                statuses += status
                assertTrue(body, "<p" in body && "Done" in body)
            }
        assertEquals(listOf(404, 404, 200), statuses)
        assertEquals(Login(Account("p1", "me@example.com"), "c"), login)
    }

    @Test
    fun stopsLogin() {
        val config = Config(Method.GOOGLE, testServer = "http://127.0.0.1:9")
        val login = BrowserLogin(config, Method.GOOGLE, "Done")
        val error = LinkedBlockingQueue<Throwable>()
        val worker = thread {
            runCatching { login.run {} }.exceptionOrNull()?.let(error::add)
        }
        Thread.sleep(200)
        login.close()
        worker.join(5000)
        assertTrue(error.poll(1, TimeUnit.SECONDS) is SyncException.Stopped)
    }

    @Test
    fun deniedInBrowser() {
        val config = Config(Method.GOOGLE, testServer = "http://127.0.0.1:9")
        val error = runCatching {
            BrowserLogin(config, Method.GOOGLE, "Done").run { page ->
                val query = page.toHttpUrl()
                val redirect = query.queryParameter("redirect_uri")!!
                val state = query.queryParameter("state")!!
                thread { get("$redirect/?error=access_denied&state=$state") }
            }
        }
            .exceptionOrNull()
        assertTrue("$error", error is SyncException.Denied)
    }
}

/** What a browser gets: the status and the page. */
private fun get(address: String): Pair<Int, String> {
    val connection = URI(address).toURL().openConnection() as HttpURLConnection
    return try {
        val status = connection.responseCode
        val stream = if (status < 400) connection.inputStream else connection.errorStream
        status to (stream?.use { it.readBytes().decodeToString() } ?: "")
    } finally {
        connection.disconnect()
    }
}
