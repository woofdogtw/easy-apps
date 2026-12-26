package tw.idv.woofdog.sync

import java.io.IOException
import java.net.ConnectException
import java.net.NoRouteToHostException
import java.net.UnknownHostException
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLHandshakeException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import okhttp3.Dispatcher
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request

/** Only for requests without a file. Those take as long as they take, and the user can cancel. */
private const val TIMEOUT_S = 30L

/** Shares the connections of all synchronizations. */
private val base by lazy {
    OkHttpClient.Builder()
        .connectTimeout(CONNECT_TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)
        .readTimeout(READ_TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)
        .writeTimeout(READ_TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)
        .build()
}

/** Requests to Google and Microsoft. */
internal class Http(config: Config) {
    private val testServer = config.testServer

    /** Its own dispatcher, so that [abort] stops only the requests of this synchronization. */
    val client: OkHttpClient =
        base
            .newBuilder()
            .dispatcher(Dispatcher())
            // Never from the encrypted connection to a plain one.
            .followSslRedirects(testServer != null)
            .build()

    /** Tests have one server for all hosts, so there the host becomes the first folder. */
    fun url(url: String): HttpUrl =
        when {
            testServer != null && url.startsWith("https://") ->
                "$testServer/${url.removePrefix("https://")}".toHttpUrl()
            else -> url.toHttpUrl()
        }

    /** For requests with small answers. */
    fun ask(request: Request): Reply = send(request, true)

    /** For requests that send or receive a file. */
    fun transfer(request: Request): Reply = send(request, false)

    private fun send(request: Request, small: Boolean): Reply {
        val call = client.newCall(request)
        if (small) call.timeout().timeout(TIMEOUT_S, TimeUnit.SECONDS)
        try {
            call.execute().use {
                return Reply(it.code, it.header("Location"), it.body.bytes())
            }
        } catch (e: IOException) {
            throw failure(e)
        }
    }

    fun abort() = client.dispatcher.cancelAll()
}

/** A complete answer, which may also be an error. */
internal class Reply(val status: Int, val location: String?, val body: ByteArray) {
    fun success(): Reply = if (status in 200..299) this else throw refusal(status, body)

    fun json(): JsonObject {
        success()
        return try {
            Json.parseToJsonElement(body.decodeToString()) as JsonObject
        } catch (e: Exception) {
            throw SyncException.Refused(describe(e))
        }
    }
}

/** The address is left out, because it may be secret. */
private fun failure(e: IOException): SyncException {
    val text = describe(e)
    return when (e) {
        is UnknownHostException,
        is ConnectException,
        is NoRouteToHostException,
        is SSLHandshakeException -> SyncException.Connect(text)
        else -> SyncException.Network(text)
    }
}

/** Both services put the details in different places, and the login has yet another format. */
internal fun refusal(status: Int, body: ByteArray): SyncException {
    val json =
        try {
            Json.parseToJsonElement(body.decodeToString()) as? JsonObject
        } catch (_: Exception) {
            null
        } ?: JsonObject(emptyMap())
    val error = json["error"]
    val login = error.string()
    val loggedOut =
        if (login != null)
            login in
                listOf(
                    "invalid_grant",
                    "interaction_required",
                    "login_required",
                    "consent_required",
                )
        else status == 401
    if (loggedOut) return SyncException.LoggedOut()
    val details = error as? JsonObject
    val reasons = (details?.get("errors") as? JsonArray)?.firstOrNull() as? JsonObject
    val codes = listOf(details?.get("code").string(), reasons?.get("reason").string())
    if (status == 507 || "storageQuotaExceeded" in codes) return SyncException.Full()
    val text = details?.get("message").string() ?: json["error_description"].string() ?: login ?: ""
    // Microsoft adds lines with numbers that only help its own support.
    val line = text.lineSequence().firstOrNull().orEmpty()
    return SyncException.Refused("$status ${reason(status)} $line".replace(Regex(" +"), " ").trim())
}

private fun JsonElement?.string(): String? =
    (this as? JsonPrimitive)?.takeIf { it.isString }?.content

/** HTTP/2 has no reason phrases, so here are the common ones. */
private fun reason(status: Int) =
    when (status) {
        400 -> "Bad Request"
        401 -> "Unauthorized"
        403 -> "Forbidden"
        404 -> "Not Found"
        409 -> "Conflict"
        412 -> "Precondition Failed"
        413 -> "Payload Too Large"
        423 -> "Locked"
        429 -> "Too Many Requests"
        500 -> "Internal Server Error"
        502 -> "Bad Gateway"
        503 -> "Service Unavailable"
        504 -> "Gateway Timeout"
        507 -> "Insufficient Storage"
        else -> ""
    }
