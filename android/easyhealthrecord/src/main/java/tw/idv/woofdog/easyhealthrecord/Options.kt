// The settings for synchronization, in the panel on the right, as in
// rust/apps/easyhealthrecord/src/ui/dialogs/options.rs.
package tw.idv.woofdog.easyhealthrecord

import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tw.idv.woofdog.sync.Account
import tw.idv.woofdog.sync.Config
import tw.idv.woofdog.sync.Method
import tw.idv.woofdog.sync.Tls

/** What the panel shows. Changes take effect when they are applied. */
class Options(saved: Config) {
    var saved by mutableStateOf(saved)
    var method by mutableStateOf(saved.method)
    var tls by mutableStateOf(saved.ftp.tls)
    var withKey by mutableStateOf(false)
    /** The copy of the key file, in the folder of the program. */
    var key by mutableStateOf<String?>(null)
    var host by mutableStateOf("")
    var port by mutableStateOf("")
    var user by mutableStateOf("")
    var secret by mutableStateOf("")
    var folder by mutableStateOf("")

    init {
        chooseMethod(saved.method)
    }

    val keyName: String?
        get() = key?.let { File(it).name }

    /** Shows what is saved for this method. Changes that were not applied are lost. */
    fun chooseMethod(method: Method) {
        this.method = method
        tls = saved.ftp.tls
        key = saved.sftp.key
        withKey = key != null
        val sftp = method == Method.SFTP
        host = if (sftp) saved.sftp.host else saved.ftp.host
        port = (if (sftp) saved.sftp.port else saved.ftp.port).toString()
        user = if (sftp) saved.sftp.user else saved.ftp.user
        folder = saved.cloud(method)?.folder ?: if (sftp) saved.sftp.folder else saved.ftp.folder
        secret = ""
    }

    /** Follows as long as the user has not chosen another port. */
    fun chooseEncryption(tls: Tls) {
        if (port == this.tls.port.toString()) port = tls.port.toString()
        this.tls = tls
    }

    fun port(): Int? = port.trim().toIntOrNull()?.takeIf { it in 1..65535 }

    fun hostProblem() = host.trim().any { it == '/' || it.isWhitespace() }

    /** The settings as they are on the screen, or `null` if the port is wrong. */
    fun draft(): Config? {
        val config = saved.copy(method = method)
        val (host, user, folder) = Triple(host.trim(), user.trim(), folder.trim())
        return when (method) {
            Method.OFF -> config
            Method.FTP ->
                config.copy(
                    ftp =
                        config.ftp.copy(
                            host = host,
                            port = port() ?: return null,
                            tls = tls,
                            user = user,
                            folder = folder,
                        ),
                )
            Method.SFTP ->
                config.copy(
                    sftp =
                        config.sftp.copy(
                            host = host,
                            port = port() ?: return null,
                            user = user,
                            key = key.takeIf { withKey },
                            folder = folder,
                        ),
                )
            Method.GOOGLE,
            Method.ONE_DRIVE ->
                config.withCloud(method, config.cloud(method)!!.copy(folder = folder))
        }
    }

    /** What would be saved, if there is something to save. */
    fun changed(): Config? {
        val draft = draft() ?: return null
        val keyIsMissing = draft.method == Method.SFTP && withKey && key == null
        val usable =
            draft.method == Method.OFF || (draft.isComplete && !hostProblem() && !keyIsMissing)
        val newSecret = draft.method != Method.OFF && secret.isNotEmpty()
        return draft.takeIf { usable && (draft != saved || newSecret) }
    }
}

fun AppModel.applyOptions(options: Options) {
    val config = options.changed() ?: return
    val name = config.secretName
    val secret = if (config.method == Method.OFF) "" else options.secret
    // The password of a server that is not used any more should not stay around.
    val before = options.saved.copy(method = config.method)
    val unused =
        before.secretName.takeIf {
            before.isComplete && config.method != Method.OFF && it != name
        }
    saveSyncConfig(config)
    panel = null
    val keys = paths.keys
    viewModelScope.launch {
        val result =
            withContext(Dispatchers.IO) {
                runCatching {
                    unused?.let(secrets::delete)
                    // Only the chosen key is kept.
                    keys.listFiles()?.filter { it.path != config.sftp.key }?.forEach { it.delete() }
                    if (secret.isNotEmpty()) secrets.save(name, secret)
                }
            }
        result.fold(
            { say(txt(R.string.options_saved)) },
            { say(txt(R.string.options_secret_failed, "error" to errorTxt(it))) },
        )
    }
}

/** Takes effect at once, even if nothing is applied. */
fun AppModel.logOut(options: Options, method: Method) {
    val config = syncConfig
    val cloud = config.cloud(method) ?: return
    val changed = config.withCloud(method, cloud.copy(account = Account()))
    saveSyncConfig(changed)
    options.saved = options.saved.withCloud(method, cloud.copy(account = Account()))
    val name = config.copy(method = method).secretName
    viewModelScope.launch(Dispatchers.IO) { runCatching { secrets.delete(name) } }
    if (method == Method.GOOGLE) revokeGoogle(getApplication(), cloud.account)
}

/** Copies the key file that the user has chosen, which the system may only lend for a moment. */
fun AppModel.copyKey(uri: Uri, options: Options) {
    val app = getApplication<android.app.Application>()
    val keys = paths.keys
    viewModelScope.launch {
        val result =
            withContext(Dispatchers.IO) {
                runCatching {
                    val resolver = app.contentResolver
                    val name =
                        resolver
                            .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                            ?.use { if (it.moveToFirst()) it.getString(0) else null }
                            ?.replace(Regex("[/\\\\]"), "_")
                            ?.ifEmpty { null } ?: "key"
                    keys.mkdirs()
                    val file = File(keys, name)
                    val bytes =
                        resolver.openInputStream(uri)?.use { it.readBytes() }
                            ?: throw java.io.FileNotFoundException(name)
                    writeAtomically(file, bytes)
                    file.path
                }
            }
        result.fold({ options.key = it }, { say(errorTxt(it)) })
    }
}
