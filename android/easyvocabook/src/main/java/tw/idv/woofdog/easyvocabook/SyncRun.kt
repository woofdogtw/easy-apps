// Synchronizing the open database: progress, questions and errors share one dialog, as in
// rust/apps/easyvocabook/src/ui/dialogs/sync.rs.
package tw.idv.woofdog.easyvocabook

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.app.NotificationCompat
import androidx.lifecycle.viewModelScope
import androidx.work.ExistingWorkPolicy
import androidx.work.ForegroundInfo
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import tw.idv.woofdog.easyvocabook.sync.Message
import tw.idv.woofdog.easyvocabook.sync.Outcome
import tw.idv.woofdog.easyvocabook.sync.Question
import tw.idv.woofdog.easyvocabook.sync.Sync
import tw.idv.woofdog.easyvocabook.sync.Task
import tw.idv.woofdog.easyvocabook.vocab.DbFile
import tw.idv.woofdog.easyvocabook.vocab.Stamp
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Config
import tw.idv.woofdog.sync.Identity
import tw.idv.woofdog.sync.Method
import tw.idv.woofdog.sync.Step
import tw.idv.woofdog.sync.SyncException

sealed interface Phase {
    /** Asks for the password, and tells what was wrong with the last one. */
    class Secret(val problem: Txt?) : Phase

    class Running(val step: Step) : Phase

    class Trust(val identity: Identity) : Phase

    class Ask(val question: Question) : Phase

    class Done(val outcome: Outcome) : Phase

    class Failed(val message: Txt, val remedy: Remedy) : Phase

    data object NotSetUp : Phase
}

/** What may help after an error, besides trying again. */
enum class Remedy {
    NONE,
    SETTINGS,
    LOGIN,
}

/** What the buttons do. */
sealed interface SyncChoice {
    data object UseSecret : SyncChoice

    data object Cancel : SyncChoice

    data object Stop : SyncChoice

    data object Continue : SyncChoice

    data class Reply(val answer: Answer) : SyncChoice

    data object Download : SyncChoice

    data object Options : SyncChoice

    data object Login : SyncChoice

    data object Retry : SyncChoice

    data object Close : SyncChoice
}

class SyncForm(val file: DbFile, val config: Config) : Form() {
    var phase by mutableStateOf<Phase>(Phase.NotSetUp)
    /** Asks whether to cancel. Meanwhile nothing new is started. */
    var confirming by mutableStateOf(false)
    var secret by mutableStateOf("")
    /** The password was entered here, or there is none. Then it is asked for when it is wrong. */
    var askAgain = false
    var sync: Sync? = null

    /** What the buttons are, from left to right, in the same order as on the desktop. */
    fun choices(): List<SyncChoice> {
        if (confirming) return listOf(SyncChoice.Continue, SyncChoice.Stop)
        val no = SyncChoice.Reply(Answer.NO)
        val yes = SyncChoice.Reply(Answer.YES)
        return when (val phase = phase) {
            is Phase.Secret -> listOf(SyncChoice.Close, SyncChoice.UseSecret)
            is Phase.Running -> listOf(SyncChoice.Cancel)
            is Phase.Trust -> listOf(yes, no)
            is Phase.Ask ->
                when (phase.question) {
                    is Question.Conflict -> listOf(no, yes)
                    is Question.Restored ->
                        listOf(
                            SyncChoice.Reply(Answer.KEEP_LOCAL),
                            SyncChoice.Reply(Answer.KEEP_REMOTE),
                            no,
                        )
                    is Question.NewerFormat -> listOf(no, yes, SyncChoice.Download)
                }
            is Phase.Done -> listOf(SyncChoice.Close)
            is Phase.Failed ->
                when (phase.remedy) {
                    Remedy.SETTINGS ->
                        listOf(SyncChoice.Options, SyncChoice.Retry, SyncChoice.Close)
                    Remedy.LOGIN -> listOf(SyncChoice.Close, SyncChoice.Login)
                    Remedy.NONE -> listOf(SyncChoice.Retry, SyncChoice.Close)
                }
            Phase.NotSetUp -> listOf(SyncChoice.Close, SyncChoice.Options)
        }
    }
}

/** The local words are newer, so the question is asked because there are none. */
fun isEmptied(local: Stamp, remote: Stamp) = local.wordsModify > remote.wordsModify

/** Whether the local words would replace the remote ones. */
fun uploads(local: Stamp, remote: Stamp) = local.wordsModify > remote.wordsModify

// ---- The settings ----

val AppModel.syncConfig: Config
    get() = Config.parse(settings.sync.toString())

fun AppModel.saveSyncConfig(config: Config) {
    updateSettings { it.copy(sync = JSONObject(config.toText())) }
}

// ---- Running ----

fun AppModel.openSync() {
    val book = book ?: return
    val form = SyncForm(book.file, syncConfig)
    this.form = form
    if (form.config.isComplete) beginSync(form)
}

/** Looks up the password first. */
private fun AppModel.beginSync(form: SyncForm) {
    form.phase = Phase.Running(Step.CONNECT)
    val name = form.config.secretName
    viewModelScope.launch {
        val secret = withContext(Dispatchers.IO) { runCatching { secrets.load(name) }.getOrNull() }
        if (this@beginSync.form !== form) return@launch
        form.askAgain = secret == null
        val config = form.config
        when {
            // The system keeps the login to Google.
            config.method == Method.GOOGLE ->
                if (config.google.account.id.isEmpty()) logIn(form) else startSync(form, "")
            secret == null && config.method.isCloud -> logIn(form)
            secret == null && form.config.needsSecret -> askSecret(form, null)
            else -> startSync(form, secret.orEmpty())
        }
    }
}

private fun askSecret(form: SyncForm, problem: Txt?) {
    form.phase = Phase.Secret(problem)
    form.confirming = false
    form.secret = ""
}

/** Starts again after the login. */
private fun AppModel.logIn(form: SyncForm) {
    closeSync(form)
    logInCloud(form.config.method) { openSync() }
}

private fun AppModel.startSync(form: SyncForm, secret: String) {
    val app = getApplication<android.app.Application>()
    val task =
        Task(
            form.file.file,
            form.file.name,
            form.config,
            secret,
            paths.syncState,
            paths.backups,
            paths.temp,
            if (form.config.method == Method.GOOGLE) GoogleAccess(app, form.config.google.account)
            else null,
        )
    val messages = Channel<Message>(Channel.UNLIMITED)
    val sync = Sync.start(task) { messages.trySend(it) }
    if (form.confirming) sync.pause()
    form.sync = sync
    form.phase = Phase.Running(Step.CONNECT)
    Keeper.begin(app, form.file.name)
    viewModelScope.launch {
        try {
            for (message in messages) {
                if (form.sync !== sync) break
                receive(form, message)
                if (message is Message.Done) break
            }
        } finally {
            Keeper.end()
        }
    }
}

private fun AppModel.receive(form: SyncForm, message: Message) {
    when (message) {
        is Message.Progress -> form.phase = Phase.Running(message.step)
        is Message.Trust -> form.phase = Phase.Trust(message.identity)
        is Message.Ask -> form.phase = Phase.Ask(message.question)
        // Microsoft replaces its tokens. The old one is valid for some time.
        is Message.Secret ->
            viewModelScope.launch(Dispatchers.IO) {
                runCatching { secrets.save(form.config.secretName, message.token) }
            }
        is Message.Done -> {
            form.sync = null
            form.confirming = false
            val outcome = message.outcome
            if (outcome != null) {
                form.phase = Phase.Done(outcome)
                val changed =
                    when (outcome) {
                        Outcome.Replaced -> true
                        is Outcome.Merged -> !outcome.merged.sameAsLocal
                        Outcome.Same,
                        Outcome.Created -> false
                    }
                if (changed) fileReplaced(form.file.file)
            } else {
                failSync(form, message.error ?: SyncException.Stopped())
            }
        }
    }
}

private fun AppModel.failSync(form: SyncForm, error: SyncException) {
    val message = syncErrorTxt(error)
    if (error is SyncException.Login || error is SyncException.Passphrase) {
        secrets.forget(form.config.secretName)
        if (form.askAgain) return askSecret(form, message)
    }
    val remedy =
        when {
            error is SyncException.LoggedOut -> Remedy.LOGIN
            error.isAboutSettings -> Remedy.SETTINGS
            else -> Remedy.NONE
        }
    form.phase = Phase.Failed(message, remedy)
}

fun AppModel.chooseSync(form: SyncForm, choice: SyncChoice) {
    when (choice) {
        SyncChoice.UseSecret -> {
            val secret = form.secret
            if (secret.isEmpty()) return
            form.askAgain = true
            secrets.remember(form.config.secretName, secret)
            startSync(form, secret)
        }
        // It is too late while files are being replaced.
        SyncChoice.Cancel -> form.confirming = form.sync?.pause() ?: true
        SyncChoice.Continue -> {
            form.confirming = false
            form.sync?.resume()
        }
        SyncChoice.Stop -> {
            closeSync(form)
            say(txt(R.string.sync_cancelled))
        }
        is SyncChoice.Reply -> {
            form.sync?.answer(choice.answer)
            form.phase =
                Phase.Running(if (form.phase is Phase.Trust) Step.CONNECT else Step.COMPARE)
        }
        SyncChoice.Download -> {
            closeSync(form)
            openUrl = DOWNLOAD
        }
        SyncChoice.Options -> {
            closeSync(form)
            panel = Panel.SYNC
        }
        SyncChoice.Login -> logIn(form)
        SyncChoice.Retry -> beginSync(form)
        SyncChoice.Close -> closeSync(form)
    }
}

/** The back key: closes the dialog only when nothing is going on. */
fun AppModel.leaveSync(form: SyncForm) {
    val choices = form.choices()
    val wayOut =
        listOf(
                SyncChoice.Continue,
                SyncChoice.Cancel,
                SyncChoice.Reply(Answer.NO),
                SyncChoice.Close,
            )
            .firstOrNull { it in choices }
    if (wayOut != null) chooseSync(form, wayOut)
}

private fun AppModel.closeSync(form: SyncForm) {
    form.sync?.cancel()
    form.sync = null
    close(form)
}

fun syncErrorTxt(error: SyncException): Txt =
    when (error) {
        is SyncException.Connect -> txt(R.string.sync_error_connect, "error" to error.error)
        is SyncException.NoTls -> txt(R.string.sync_error_no_tls, "error" to error.error)
        is SyncException.Login -> txt(R.string.sync_error_login)
        is SyncException.LoggedOut -> txt(R.string.sync_error_logged_out)
        is SyncException.Denied -> txt(R.string.sync_error_denied)
        is SyncException.Full -> txt(R.string.sync_error_full)
        is SyncException.Untrusted -> txt(R.string.sync_error_untrusted)
        is SyncException.KeyFile -> txt(R.string.sync_error_key_file, "error" to error.error)
        is SyncException.Passphrase -> txt(R.string.sync_error_passphrase)
        is SyncException.Folder -> txt(R.string.sync_error_folder)
        is SyncException.SeveralFolders ->
            txt(R.string.sync_error_several_folders, "name" to error.name)
        is SyncException.Missing -> txt(R.string.sync_error_missing, "name" to error.name)
        is SyncException.Network -> txt(R.string.sync_error_network, "error" to error.error)
        is SyncException.Refused -> txt(R.string.sync_error_refused, "error" to error.error)
        is SyncException.Damaged -> txt(R.string.sync_error_damaged)
        is SyncException.RemoteInvalid -> txt(R.string.sync_error_remote_invalid)
        is SyncException.Incompatible -> txt(R.string.sync_error_other_language)
        is SyncException.LocalInvalid -> txt(R.string.sync_error_local_invalid)
        is SyncException.LocalChanged -> txt(R.string.sync_error_local_changed)
        is SyncException.Local ->
            txt(R.string.sync_error_local, "error" to errorTxt(error.cause ?: error))
        is SyncException.Stopped -> txt(R.string.sync_error_stopped)
    }

// ---- In the background ----

/**
 * Keeps the process alive while a synchronization runs, also when the user switches to another app.
 * The work itself runs on the thread of [Sync]; this only waits for it.
 */
object Keeper {
    private val lock = Object()
    private var running = 0
    @Volatile var name = ""

    fun begin(context: Context, name: String) {
        synchronized(lock) { running += 1 }
        this.name = name
        val request =
            OneTimeWorkRequestBuilder<KeepWorker>()
                .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
                .build()
        WorkManager.getInstance(context).enqueueUniqueWork("sync", ExistingWorkPolicy.KEEP, request)
    }

    fun end() =
        synchronized(lock) {
            running -= 1
            lock.notifyAll()
        }

    /** Returns when nothing runs any more, or after [limit] milliseconds. */
    fun await(limit: Long) {
        val until = System.currentTimeMillis() + limit
        synchronized(lock) {
            while (running > 0) {
                val left = until - System.currentTimeMillis()
                if (left <= 0) return
                lock.wait(left)
            }
        }
    }
}

class KeepWorker(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
    override fun doWork(): Result {
        // A question may wait for the user, but not for ever.
        Keeper.await(10 * 60 * 1000L)
        return Result.success()
    }

    /** Only before Android 12, where expedited work runs as a service with a notification. */
    override fun getForegroundInfo(): ForegroundInfo {
        val context = applicationContext
        val manager = context.getSystemService(NotificationManager::class.java)
        val res = context.resources
        val channel =
            NotificationChannel(
                "sync",
                res.getString(R.string.notify_sync_channel),
                NotificationManager.IMPORTANCE_LOW,
            )
        manager.createNotificationChannel(channel)
        val notification =
            NotificationCompat.Builder(context, "sync")
                .setSmallIcon(R.drawable.ic_refresh_cw)
                .setContentTitle(res.tr(R.string.notify_sync_running, "name" to Keeper.name))
                .setOngoing(true)
                .build()
        return ForegroundInfo(1, notification)
    }
}
