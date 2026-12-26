package tw.idv.woofdog.sync

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put

enum class Method(val key: String) {
    OFF("off"),
    FTP("ftp"),
    SFTP("sftp"),
    GOOGLE("google"),
    ONE_DRIVE("one_drive");

    /** Whether the user logs in with a browser. What is kept instead of a password is a token. */
    val isCloud
        get() = this == GOOGLE || this == ONE_DRIVE
}

enum class Tls(val key: String) {
    EXPLICIT("explicit"),
    IMPLICIT("implicit"),

    /** Everything is sent in plain text. */
    OFF("off");

    val port
        get() = if (this == IMPLICIT) 990 else 21
}

data class Ftp(
    val host: String = "",
    val port: Int = Tls.EXPLICIT.port,
    val tls: Tls = Tls.EXPLICIT,
    val user: String = "",
    val folder: String = "",
)

data class Sftp(
    val host: String = "",
    val port: Int = 22,
    val user: String = "",
    /** Logs in with this private key instead of a password. The program keeps its own copy. */
    val key: String? = null,
    val folder: String = "",
)

/** Who has logged in. Empty when nobody has. */
data class Account(
    /** Never changes, unlike the name. */
    val id: String = "",
    /** The mail address if it is known, to show it to the user. */
    val name: String = "",
)

/** Google Drive or OneDrive. */
data class Cloud(val account: Account = Account(), val folder: String = "")

/**
 * What the user has set up. Passwords are not part of it. The JSON has the same keys as the
 * settings of the desktop version.
 */
data class Config(
    val method: Method = Method.OFF,
    val ftp: Ftp = Ftp(),
    val sftp: Sftp = Sftp(),
    val google: Cloud = Cloud(),
    val onedrive: Cloud = Cloud(),
    /** Stands in for a server in tests; there is no way to choose it in the program. */
    val testFolder: File? = null,
    /** The address of a server that stands in for Google and Microsoft, also only in tests. */
    val testServer: String? = null,
) {
    /** Whether there is enough to connect to a server. The program asks for logins later. */
    val isComplete
        get() =
            when (method) {
                Method.GOOGLE,
                Method.ONE_DRIVE -> OAuth.isAvailable(this, method)
                Method.OFF -> false
                Method.FTP -> ftp.host.isNotBlank() && ftp.user.isNotBlank()
                Method.SFTP -> sftp.host.isNotBlank() && sftp.user.isNotBlank()
            }

    /** The server without the folder. Fingerprints and passwords belong to it. */
    val server
        get() =
            when (method) {
                Method.OFF -> ""
                Method.FTP -> "ftp://${ftp.host}:${ftp.port}"
                Method.SFTP -> "sftp://${sftp.host}:${sftp.port}"
                Method.GOOGLE -> "Google Drive"
                Method.ONE_DRIVE -> "OneDrive"
            }

    private val user
        get() =
            when (method) {
                Method.OFF -> ""
                Method.FTP -> ftp.user
                Method.SFTP -> sftp.user
                Method.GOOGLE -> google.account.id
                Method.ONE_DRIVE -> onedrive.account.id
            }

    /** Tells one remote file from all others, to remember when it was synchronized. */
    fun location(name: String): String {
        val folder =
            when (method) {
                Method.OFF -> ""
                Method.FTP -> ftp.folder
                Method.SFTP -> sftp.folder
                Method.GOOGLE -> google.folder
                Method.ONE_DRIVE -> onedrive.folder
            }
        return "$server $user ${folder.trimEnd('/')}/$name"
    }

    fun cloud(method: Method): Cloud? =
        when (method) {
            Method.GOOGLE -> google
            Method.ONE_DRIVE -> onedrive
            else -> null
        }

    fun withCloud(method: Method, cloud: Cloud): Config =
        when (method) {
            Method.GOOGLE -> copy(google = cloud)
            Method.ONE_DRIVE -> copy(onedrive = cloud)
            else -> this
        }

    /** The name under which the password, the passphrase of the key or the token is kept. */
    val secretName
        get() =
            when {
                method == Method.SFTP && sftp.key != null -> "key ${sftp.key}"
                // There is only one account, whose name is not known before the login.
                method.isCloud -> server
                else -> "$server $user"
            }

    /** A key may have no passphrase, but a login always has a password. */
    val needsSecret
        get() =
            when (method) {
                Method.OFF -> false
                Method.SFTP -> sftp.key == null
                else -> true
            }

    fun toJson(): JsonObject = buildJsonObject {
        put("method", method.key)
        put(
            "ftp",
            buildJsonObject {
                put("host", ftp.host)
                put("port", ftp.port)
                put("tls", ftp.tls.key)
                put("user", ftp.user)
                put("folder", ftp.folder)
            },
        )
        put(
            "sftp",
            buildJsonObject {
                put("host", sftp.host)
                put("port", sftp.port)
                put("user", sftp.user)
                put("key", sftp.key)
                put("folder", sftp.folder)
            },
        )
        put("google", google.toJson())
        put("onedrive", onedrive.toJson())
    }

    /** The JSON as text, for programs that do not read JSON with the same library. */
    fun toText(): String = toJson().toString()

    companion object {
        fun parse(text: String): Config =
            fromJson(runCatching { Json.parseToJsonElement(text) }.getOrNull())

        /** Missing or wrong values give the defaults. */
        fun fromJson(json: JsonElement?): Config {
            val o = json as? JsonObject ?: return Config()
            val ftp = o.obj("ftp")
            val tls = Tls.entries.find { it.key == ftp.text("tls") } ?: Tls.EXPLICIT
            val sftp = o.obj("sftp")
            return Config(
                method = Method.entries.find { it.key == o.text("method") } ?: Method.OFF,
                ftp =
                    Ftp(
                        host = ftp.text("host"),
                        port = ftp.port() ?: tls.port,
                        tls = tls,
                        user = ftp.text("user"),
                        folder = ftp.text("folder"),
                    ),
                sftp =
                    Sftp(
                        host = sftp.text("host"),
                        port = sftp.port() ?: 22,
                        user = sftp.text("user"),
                        key = sftp.text("key").ifEmpty { null },
                        folder = sftp.text("folder"),
                    ),
                google = cloudOf(o.obj("google")),
                onedrive = cloudOf(o.obj("onedrive")),
            )
        }

        private fun cloudOf(o: JsonObject): Cloud {
            val account = o.obj("account")
            return Cloud(Account(account.text("id"), account.text("name")), o.text("folder"))
        }
    }
}

private fun Cloud.toJson() = buildJsonObject {
    put(
        "account",
        buildJsonObject {
            put("id", account.id)
            put("name", account.name)
        },
    )
    put("folder", folder)
}

internal fun JsonObject.obj(name: String): JsonObject =
    this[name] as? JsonObject ?: JsonObject(emptyMap())

internal fun JsonObject.text(name: String): String =
    (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: ""

private fun JsonObject.port(): Int? =
    (this["port"] as? JsonPrimitive)?.intOrNull?.takeIf { it in 1..65535 }
