package tw.idv.woofdog.sync

import java.security.SecureRandom
import java.util.Base64
import kotlinx.serialization.json.JsonObject
import okhttp3.FormBody
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.Request

/** Everything in Google Drive, so that the folders made on the website can be used too. */
const val GOOGLE_SCOPE = "https://www.googleapis.com/auth/drive"

/** How the program is known to the services, see `oauth/README.md`. `null` where it is not. */
data class Clients(
    val googleId: String? = null,
    /** Google gives one to programs that cannot keep it secret too. */
    val googleSecret: String? = null,
    val microsoftId: String? = null,
    /** The system logs in to Google, and gives [Access] to the synchronization instead. */
    val googleBySystem: Boolean = false,
)

internal class Service(
    val authorize: String,
    val token: String,
    val scope: String,
    /** More parameters for the page where the user logs in. */
    val parameters: List<Pair<String, String>>,
    val clientId: String,
    val clientSecret: String?,
)

/** Who has logged in, and the token that gives access to the files. Keep it like a password. */
data class Login(val account: Account, val secret: String)

/**
 * Logging in to Google and Microsoft in a browser, with the code flow and PKCE (RFC 7636). What is
 * kept is a refresh token, never the password.
 */
object OAuth {
    @Volatile private var clients = Clients()

    /** Called once when the program starts. */
    fun register(clients: Clients) {
        this.clients = clients
    }

    /** `null` when this program was built without being registered at the service. */
    internal fun service(config: Config, method: Method): Service? {
        val clients = clients
        val test = config.testServer != null
        fun id(id: String?) = if (test) "test" else id
        return when (method) {
            Method.GOOGLE ->
                Service(
                    authorize = "https://accounts.google.com/o/oauth2/v2/auth",
                    token = "https://oauth2.googleapis.com/token",
                    // With `drive.file`, it could not see the folders made on the website.
                    scope = GOOGLE_SCOPE,
                    // Without these, there is no new refresh token for a second login.
                    parameters =
                        listOf("access_type" to "offline", "prompt" to "select_account consent"),
                    clientId = id(clients.googleId) ?: return null,
                    clientSecret = clients.googleSecret,
                )
            Method.ONE_DRIVE ->
                Service(
                    authorize = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize",
                    token = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token",
                    scope = "offline_access Files.ReadWrite",
                    parameters = listOf("prompt" to "select_account"),
                    clientId = id(clients.microsoftId) ?: return null,
                    clientSecret = null,
                )
            else -> null
        }
    }

    /** Whether the user can log in to this service. */
    fun isAvailable(config: Config, method: Method) =
        (method == Method.GOOGLE && clients.googleBySystem) || service(config, method) != null

    /** Blocks; who has logged in, for an access token that the system has given. */
    fun account(config: Config, method: Method, token: String): Account {
        val http = Http(config)
        return if (method == Method.ONE_DRIVE) OneDrive.account(http, token)
        else Google.account(http, token)
    }

    /** 43 characters that nobody can guess, for the state and the verifier. */
    fun random(): String {
        val bytes = ByteArray(32).also { SecureRandom().nextBytes(it) }
        return Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
    }

    /** The page where the user logs in, which sends the result to [redirect]. */
    fun page(
        config: Config,
        method: Method,
        redirect: String,
        state: String,
        verifier: String,
    ): String {
        val service = service(config, method) ?: throw unavailable()
        val challenge =
            Base64.getUrlEncoder().withoutPadding().encodeToString(sha256(verifier.toByteArray()))
        val url =
            Http(config)
                .url(service.authorize)
                .newBuilder()
                .addQueryParameter("client_id", service.clientId)
                .addQueryParameter("response_type", "code")
                .addQueryParameter("redirect_uri", redirect)
                .addQueryParameter("scope", service.scope)
                .addQueryParameter("state", state)
                .addQueryParameter("code_challenge", challenge)
                .addQueryParameter("code_challenge_method", "S256")
        for ((key, value) in service.parameters) url.addQueryParameter(key, value)
        return url.build().toString()
    }

    /**
     * The code that the service has sent to [redirect], or `null` when the address is something
     * else: the browser also asks for an icon, and other pages must not log in to their account.
     */
    fun codeOf(address: String, redirect: String, expected: String): String? {
        val url = address.toHttpUrlOrNull() ?: return null
        val target = redirect.toHttpUrlOrNull() ?: return null
        if (url.encodedPath != target.encodedPath || url.queryParameter("state") != expected) {
            return null
        }
        url.queryParameter("code")?.let {
            return it
        }
        val error = url.queryParameter("error") ?: return null
        if (error == "access_denied") throw SyncException.Denied()
        throw SyncException.Refused(url.queryParameter("error_description") ?: error)
    }

    /** Blocks; asks the service for the tokens and the account. */
    fun finish(
        config: Config,
        method: Method,
        code: String,
        redirect: String,
        verifier: String,
    ): Login {
        val http = Http(config)
        val service = service(config, method) ?: throw unavailable()
        val grant =
            listOf(
                "grant_type" to "authorization_code",
                "code" to code,
                "redirect_uri" to redirect,
                "code_verifier" to verifier,
            )
        val tokens = requestTokens(http, service, grant)
        if (!hasAccess(tokens, service)) throw SyncException.Denied()
        val secret =
            tokens.text("refresh_token").ifEmpty {
                throw SyncException.Refused("no refresh token")
            }
        val access = tokens.text("access_token")
        val account =
            if (method == Method.ONE_DRIVE) OneDrive.account(http, access)
            else Google.account(http, access)
        return Login(account, secret)
    }
}

internal fun unavailable() = SyncException.Refused("this program is not registered at the service")

/**
 * Google lets users allow less than what was asked for, and older versions of this program have
 * asked for less.
 */
private fun hasAccess(tokens: JsonObject, service: Service): Boolean {
    val scope = tokens.text("scope")
    return service.scope != GOOGLE_SCOPE || scope.isEmpty() || GOOGLE_SCOPE in scope.split(' ')
}

private fun requestTokens(
    http: Http,
    service: Service,
    grant: List<Pair<String, String>>,
): JsonObject {
    val form = FormBody.Builder()
    for ((key, value) in grant) form.add(key, value)
    form.add("client_id", service.clientId)
    service.clientSecret?.let { form.add("client_secret", it) }
    val request = Request.Builder().url(http.url(service.token)).post(form.build()).build()
    return http.ask(request).json()
}

/** Gives an access token, which lasts long enough for one synchronization. */
fun interface Access {
    /** Blocks, and throws [SyncException], such as [SyncException.LoggedOut]. */
    fun token(): String
}

/** The access that a refresh token gives. Microsoft replaces the token from time to time. */
internal class Refresh(
    private val http: Http,
    private val service: Service,
    private var refreshToken: String,
    private val renewed: (String) -> Unit,
) : Access {
    override fun token(): String {
        val grant = listOf("grant_type" to "refresh_token", "refresh_token" to refreshToken)
        val tokens = requestTokens(http, service, grant)
        if (!hasAccess(tokens, service)) throw SyncException.LoggedOut()
        val token = tokens.text("refresh_token")
        if (token.isNotEmpty() && token != refreshToken) {
            refreshToken = token
            renewed(token)
        }
        return tokens.text("access_token")
    }
}

/** Makes requests in the name of the user. */
internal class Session(val http: Http, private val access: Access) {
    private var token = ""

    fun connect() {
        token = access.token()
    }

    fun request(url: HttpUrl): Request.Builder =
        Request.Builder().url(url).header("Authorization", "Bearer $token")
}
