// Logging in to Google and Microsoft, as in rust/apps/easyhealthrecord/src/ui/dialogs/login.rs.
// The system logs in to Google; Microsoft is logged in to in the browser, as on the desktop.
package tw.idv.woofdog.easyhealthrecord

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.Intent
import androidx.activity.result.ActivityResult
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.AuthorizationResult
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.auth.api.identity.RevokeAccessRequest
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.common.api.ApiException
import com.google.android.gms.common.api.CommonStatusCodes
import com.google.android.gms.common.api.Scope
import com.google.android.gms.tasks.Tasks
import java.security.MessageDigest
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tw.idv.woofdog.sync.Access
import tw.idv.woofdog.sync.Account
import tw.idv.woofdog.sync.BrowserLogin
import tw.idv.woofdog.sync.Clients
import tw.idv.woofdog.sync.Config
import tw.idv.woofdog.sync.GOOGLE_SCOPE
import tw.idv.woofdog.sync.Method
import tw.idv.woofdog.sync.OAuth
import tw.idv.woofdog.sync.SyncException

/** What comes after the login, such as the synchronization that needed it. */
typealias Next = AppModel.() -> Unit

/** Waits while the user logs in to Microsoft in the browser. */
class LoginForm(val method: Method, val next: Next?) : Form() {
    /** The page in the browser. */
    var page by mutableStateOf<String?>(null)
    var error by mutableStateOf<Txt?>(null)
    /** `null` when it has failed. */
    var login: BrowserLogin? = null
}

fun company(method: Method) = if (method == Method.ONE_DRIVE) "Microsoft" else "Google"

/** Tells the shared code how this program is known to the services. Once, when it starts. */
fun registerClients(context: Context) {
    val play = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(context)
    OAuth.register(
        Clients(
            microsoftId = reveal("SYNC_MICROSOFT_CLIENT_ID", BuildConfig.HIDDEN_MICROSOFT_ID),
            googleBySystem = play == ConnectionResult.SUCCESS,
        ),
    )
}

/** Undoes what the build has done to keep the value from being found by searching the program. */
private fun reveal(name: String, hidden: String): String? {
    if (hidden.isEmpty()) return null
    val key = MessageDigest.getInstance("SHA-256").digest(name.toByteArray())
    val bytes =
        hidden.chunked(2).mapIndexed { i, byte ->
            (byte.toInt(16) xor key[i % key.size].toInt()).toByte()
        }
    return bytes.toByteArray().decodeToString()
}

fun AppModel.logInCloud(method: Method, next: Next? = null) {
    if (method == Method.GOOGLE) return authorizeGoogle(next)
    val form = LoginForm(method, next)
    this.form = form
    beginLogin(form)
}

fun AppModel.beginLogin(form: LoginForm) {
    form.page = null
    form.error = null
    val app = getApplication<Application>()
    val login =
        try {
            BrowserLogin(syncConfig, form.method, app.getString(R.string.login_page))
        } catch (e: SyncException) {
            form.error = syncErrorTxt(e)
            return
        }
    form.login = login
    viewModelScope.launch {
        val result =
            withContext(Dispatchers.IO) {
                runCatching {
                    login.run { page ->
                        viewModelScope.launch {
                            if (form.login === login) {
                                form.page = page
                                loginPage = page
                            }
                        }
                    }
                }
            }
        if (form.login !== login) return@launch
        form.login = null
        result.fold(
            {
                comeBack(app)
                close(form)
                finishLogin(form.method, it.account, it.secret, form.next)
            },
            { form.error = syncErrorTxt(it as? SyncException ?: SyncException.Local(it)) },
        )
    }
}

/** Cancel and the back key. */
fun AppModel.closeLogin(form: LoginForm) {
    form.login?.close()
    form.login = null
    close(form)
}

/**
 * The browser is in front of the program, in the same task. Bringing the program back closes it;
 * where the system does not allow that, the page tells the user to close it.
 */
private fun comeBack(app: Application) {
    val intent =
        Intent(app, MainActivity::class.java)
            .addFlags(
                Intent.FLAG_ACTIVITY_NEW_TASK or
                    Intent.FLAG_ACTIVITY_CLEAR_TOP or
                    Intent.FLAG_ACTIVITY_SINGLE_TOP,
            )
    runCatching { app.startActivity(intent) }
}

/** Keeps who has logged in, and the token where there is one. */
private suspend fun AppModel.finishLogin(
    method: Method,
    account: Account,
    secret: String?,
    next: Next?,
) {
    val config = syncConfig
    saveSyncConfig(config.withCloud(method, config.cloud(method)!!.copy(account = account)))
    options?.let {
        it.saved = it.saved.withCloud(method, it.saved.cloud(method)!!.copy(account = account))
    }
    if (secret != null) {
        val name = Config(method = method).secretName
        val saved = withContext(Dispatchers.IO) { runCatching { secrets.save(name, secret) } }
        saved.exceptionOrNull()?.let {
            return say(txt(R.string.options_secret_failed, "error" to errorTxt(it)))
        }
    }
    next?.invoke(this)
}

// ---- Google ----

private fun googleRequest(account: String?, choose: Boolean): AuthorizationRequest {
    val builder = AuthorizationRequest.builder().setRequestedScopes(listOf(Scope(GOOGLE_SCOPE)))
    if (choose) builder.setPrompt(AuthorizationRequest.Prompt.SELECT_ACCOUNT)
    account?.let { builder.setAccount(android.accounts.Account(it, "com.google")) }
    return builder.build()
}

/** The account that the system knows, if the name is a mail address. */
private fun systemAccount(account: Account) = account.name.takeIf { '@' in it }

/** The system shows the accounts on the device, and asks to allow the access the first time. */
private fun AppModel.authorizeGoogle(next: Next?) {
    val app = getApplication<Application>()
    Identity.getAuthorizationClient(app)
        .authorize(googleRequest(null, choose = true))
        .addOnSuccessListener { result ->
            val intent = result.pendingIntent
            if (result.hasResolution() && intent != null) {
                request = Request.Authorize(intent.intentSender, next)
            } else {
                authorizedGoogle(result, next)
            }
        }
        .addOnFailureListener { say(syncErrorTxt(googleError(it))) }
}

/** What the screens of the system have given. */
fun AppModel.authorizedGoogle(activityResult: ActivityResult, next: Next?) {
    if (activityResult.resultCode != Activity.RESULT_OK) return
    val app = getApplication<Application>()
    val result =
        try {
            Identity.getAuthorizationClient(app)
                .getAuthorizationResultFromIntent(activityResult.data)
        } catch (e: ApiException) {
            return say(syncErrorTxt(googleError(e)))
        }
    authorizedGoogle(result, next)
}

private fun AppModel.authorizedGoogle(result: AuthorizationResult, next: Next?) {
    val token = result.accessToken
    // The user may allow less than what was asked for.
    if (token == null || GOOGLE_SCOPE !in result.grantedScopes) {
        return say(syncErrorTxt(SyncException.Denied()))
    }
    val config = syncConfig
    viewModelScope.launch {
        val account =
            withContext(Dispatchers.IO) {
                runCatching { OAuth.account(config, Method.GOOGLE, token) }
            }
        account.fold(
            { finishLogin(Method.GOOGLE, it, null, next) },
            { say(syncErrorTxt(it as? SyncException ?: SyncException.Local(it))) },
        )
    }
}

/** The program asks for nothing on the device after logging out. */
fun revokeGoogle(context: Context, account: Account) {
    val name = systemAccount(account) ?: return
    val request =
        RevokeAccessRequest.builder()
            .setAccount(android.accounts.Account(name, "com.google"))
            .setScopes(listOf(Scope(GOOGLE_SCOPE)))
            .build()
    runCatching { Identity.getAuthorizationClient(context).revokeAccess(request) }
}

/** The access for one synchronization, which the system gives without asking the user. */
class GoogleAccess(private val context: Context, private val account: Account) : Access {
    override fun token(): String {
        val request = googleRequest(systemAccount(account), choose = false)
        val result =
            try {
                Tasks.await(
                    Identity.getAuthorizationClient(context).authorize(request),
                    30,
                    TimeUnit.SECONDS,
                )
            } catch (e: ExecutionException) {
                throw googleError(e.cause ?: e)
            } catch (_: TimeoutException) {
                throw SyncException.Network("timeout")
            } catch (_: InterruptedException) {
                throw SyncException.Stopped()
            }
        // The user has taken the access back, or removed the account from the device.
        if (result.hasResolution()) throw SyncException.LoggedOut()
        return result.accessToken ?: throw SyncException.LoggedOut()
    }
}

private fun googleError(e: Throwable): SyncException =
    when {
        e is SyncException -> e
        e is ApiException && e.statusCode == CommonStatusCodes.NETWORK_ERROR ->
            SyncException.Network(e.message ?: "network")
        e is ApiException && e.statusCode == CommonStatusCodes.CANCELED -> SyncException.Denied()
        else -> SyncException.Refused(e.message ?: e.toString())
    }
