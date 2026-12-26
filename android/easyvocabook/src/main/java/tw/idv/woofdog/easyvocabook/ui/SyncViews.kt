// The synchronization dialog and its settings, as in rust/apps/easyvocabook/src/ui/dialogs.
package tw.idv.woofdog.easyvocabook.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyvocabook.AppModel
import tw.idv.woofdog.easyvocabook.LoginForm
import tw.idv.woofdog.easyvocabook.Options
import tw.idv.woofdog.easyvocabook.Phase
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.Request
import tw.idv.woofdog.easyvocabook.SyncChoice
import tw.idv.woofdog.easyvocabook.SyncForm
import tw.idv.woofdog.easyvocabook.applyOptions
import tw.idv.woofdog.easyvocabook.beginLogin
import tw.idv.woofdog.easyvocabook.chooseSync
import tw.idv.woofdog.easyvocabook.closeLogin
import tw.idv.woofdog.easyvocabook.company
import tw.idv.woofdog.easyvocabook.count
import tw.idv.woofdog.easyvocabook.isEmptied
import tw.idv.woofdog.easyvocabook.logInCloud
import tw.idv.woofdog.easyvocabook.logOut
import tw.idv.woofdog.easyvocabook.sync.Outcome
import tw.idv.woofdog.easyvocabook.sync.Question
import tw.idv.woofdog.easyvocabook.text
import tw.idv.woofdog.easyvocabook.timeText
import tw.idv.woofdog.easyvocabook.tr
import tw.idv.woofdog.easyvocabook.uploads
import tw.idv.woofdog.easyvocabook.vocab.Database
import tw.idv.woofdog.easyvocabook.vocab.Side
import tw.idv.woofdog.easyvocabook.vocab.Stamp
import tw.idv.woofdog.sync.Answer
import tw.idv.woofdog.sync.Identity
import tw.idv.woofdog.sync.Method
import tw.idv.woofdog.sync.OAuth
import tw.idv.woofdog.sync.Step
import tw.idv.woofdog.sync.Tls

// ---- The dialog ----

@Composable
fun SyncView(model: AppModel, form: SyncForm) {
    val phase = form.phase
    val choices = form.choices()
    // Tapping beside it must not stop anything.
    AlertBox(
        syncTitle(form),
        null,
        {
            for (choice in choices) {
                val replacing = (phase as? Phase.Running)?.step == Step.REPLACE
                AlertButton(
                    choiceLabel(form, choice),
                    danger = choice == SyncChoice.Stop,
                    enabled = !(choice == SyncChoice.Cancel && replacing),
                ) {
                    model.chooseSync(form, choice)
                }
            }
        },
    ) {
        if (form.confirming) {
            Text(stringResource(R.string.sync_confirm_cancel))
            return@AlertBox
        }
        when (phase) {
            is Phase.Secret -> {
                Note(form.config.server)
                val label =
                    if (form.config.needsSecret) R.string.options_password
                    else R.string.options_passphrase
                Field(stringResource(label), phase.problem?.text()) {
                    TextInput(form.secret, { form.secret = it }, secret = true)
                }
            }
            is Phase.Running -> {
                LinearProgressIndicator(
                    { phase.step.percent / 100f },
                    Modifier.fillMaxWidth(),
                    color = palette.link,
                )
                Text(stringResource(stepText(phase.step)))
            }
            is Phase.Trust -> IdentityView(phase.identity)
            is Phase.Ask -> QuestionView(form, phase.question)
            is Phase.Done -> Done(phase.outcome)
            is Phase.Failed ->
                Banner(palette.danger, R.drawable.ic_triangle_alert, phase.message.text())
            Phase.NotSetUp -> Text(stringResource(R.string.sync_not_set_up))
        }
    }
}

/** Waits for the login in the browser, as on the desktop. */
@Composable
fun LoginView(model: AppModel, form: LoginForm) {
    val company = company(form.method)
    val error = form.error
    AlertBox(
        tr(R.string.login_title, "company" to company),
        null,
        {
            AlertButton(stringResource(R.string.button_cancel)) { model.closeLogin(form) }
            if (error != null) {
                AlertButton(stringResource(R.string.book_retry)) { model.beginLogin(form) }
            } else {
                val page = form.page
                AlertButton(stringResource(R.string.login_open), enabled = page != null) {
                    model.loginPage = page
                }
            }
        },
    ) {
        if (error != null) {
            Banner(palette.danger, R.drawable.ic_triangle_alert, error.text())
        } else {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(
                    Modifier.size(20.dp),
                    color = palette.link,
                    strokeWidth = 2.dp,
                )
                Spacer(Modifier.width(12.dp))
                Text(tr(R.string.login_waiting, "company" to company))
            }
        }
        val promise =
            if (form.method == Method.ONE_DRIVE) R.string.login_promise_onedrive
            else R.string.login_promise_google
        Note(stringResource(promise))
    }
}

@Composable
private fun syncTitle(form: SyncForm): String {
    val phase = form.phase
    val id =
        when {
            form.confirming -> R.string.sync_title
            phase is Phase.Trust ->
                if (phase.identity.previous != null) R.string.sync_title_changed
                else R.string.sync_title_unknown
            phase is Phase.Ask ->
                when (val q = phase.question) {
                    is Question.Conflict -> R.string.sync_title_conflict
                    is Question.Restored ->
                        if (isEmptied(q.local, q.remote)) R.string.sync_title_emptied
                        else R.string.sync_title_restored
                    is Question.NewerFormat -> R.string.sync_title_newer_format
                }
            else -> R.string.sync_title
        }
    return stringResource(id)
}

@Composable
private fun choiceLabel(form: SyncForm, choice: SyncChoice): String {
    val phase = form.phase
    val id =
        when {
            choice == SyncChoice.Reply(Answer.YES) && phase is Phase.Trust ->
                if (phase.identity.previous != null) R.string.sync_trust_new
                else R.string.sync_trust
            choice == SyncChoice.Reply(Answer.NO) && phase is Phase.Trust -> R.string.sync_stop
            choice == SyncChoice.Stop -> R.string.sync_stop
            choice == SyncChoice.Reply(Answer.YES) &&
                phase is Phase.Ask &&
                phase.question is Question.Conflict -> {
                val q = phase.question as Question.Conflict
                if (uploads(q.local, q.remote)) R.string.sync_overwrite_remote
                else R.string.sync_overwrite_local
            }
            choice == SyncChoice.Reply(Answer.YES) || choice == SyncChoice.Continue ->
                R.string.sync_continue
            choice == SyncChoice.Reply(Answer.KEEP_LOCAL) -> R.string.sync_keep_local
            choice == SyncChoice.Reply(Answer.KEEP_REMOTE) -> R.string.sync_keep_remote
            choice == SyncChoice.Reply(Answer.NO) || choice == SyncChoice.Cancel ->
                R.string.button_cancel
            choice == SyncChoice.Close && (phase is Phase.Secret || phase == Phase.NotSetUp) ->
                R.string.button_cancel
            choice == SyncChoice.UseSecret -> R.string.button_ok
            choice == SyncChoice.Download -> R.string.sync_update_first
            choice == SyncChoice.Options -> R.string.app_sync_options
            choice == SyncChoice.Login -> logInLabel(form.config.method)
            choice == SyncChoice.Retry -> R.string.book_retry
            else -> R.string.button_close
        }
    return stringResource(id)
}

/** Google is logged in to by the system, and Microsoft in the browser. */
private fun logInLabel(method: Method) =
    if (method == Method.GOOGLE) R.string.options_log_in_system else R.string.options_log_in

private fun stepText(step: Step) =
    when (step) {
        Step.CONNECT -> R.string.sync_connecting
        Step.COMPARE -> R.string.sync_comparing
        Step.UPLOAD -> R.string.sync_uploading
        Step.VERIFY -> R.string.sync_verifying
        Step.REPLACE -> R.string.sync_replacing
    }

/** The words and the answers are not treated the same way, so each has its own line. */
@Composable
private fun Done(outcome: Outcome) {
    val text =
        when (outcome) {
            Outcome.Same -> R.string.sync_same
            Outcome.Created -> R.string.sync_created
            Outcome.Replaced -> R.string.sync_replaced
            is Outcome.Merged -> R.string.sync_done
        }
    Banner(palette.success, R.drawable.ic_circle_check, stringResource(text))
    if (outcome !is Outcome.Merged) return
    val words =
        when (outcome.words) {
            null -> stringResource(R.string.sync_nothing_new)
            Side.LOCAL -> stringResource(R.string.sync_words_uploaded)
            Side.REMOTE -> stringResource(R.string.sync_words_downloaded)
        }
    val merged = outcome.merged
    val practice =
        if (merged.fromLocal == 0 && merged.fromRemote == 0) {
            stringResource(R.string.sync_nothing_new)
        } else {
            tr(
                R.string.sync_practice_merged,
                "local" to count(merged.fromLocal),
                "remote" to count(merged.fromRemote),
            )
        }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Line(stringResource(R.string.sync_words)) { Text(words) }
        Line(stringResource(R.string.sync_practice)) { Text(practice) }
    }
}

/** A message with a colored edge, like the alerts of the desktop version. */
@Composable
private fun Banner(color: Color, icon: Int, text: String) {
    Row(
        Modifier.fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .background(color.copy(alpha = 0.12f))
            .padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Ic(icon)
        Text(text, Modifier.weight(1f), fontSize = 14.sp)
    }
}

@Composable
private fun Code(text: String) {
    Text(text, fontFamily = FontFamily.Monospace, fontSize = 13.sp)
}

@Composable
private fun IdentityView(identity: Identity) {
    val previous = identity.previous
    if (previous != null) {
        Banner(
            palette.danger,
            R.drawable.ic_triangle_alert,
            stringResource(R.string.sync_identity_changed),
        )
    } else {
        Banner(
            palette.warning,
            R.drawable.ic_triangle_alert,
            stringResource(R.string.sync_identity_unknown),
        )
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            stringResource(R.string.sync_server),
            color = palette.mutedForeground,
            fontSize = 13.sp,
        )
        Code(identity.server)
        if (previous != null) {
            Text(
                stringResource(R.string.sync_fingerprint_old),
                color = palette.mutedForeground,
                fontSize = 13.sp,
            )
            Code(previous)
            Text(
                stringResource(R.string.sync_fingerprint_new),
                color = palette.mutedForeground,
                fontSize = 13.sp,
            )
        } else {
            Text(
                stringResource(R.string.sync_fingerprint),
                color = palette.mutedForeground,
                fontSize = 13.sp,
            )
        }
        Code(identity.fingerprint)
    }
}

@Composable
private fun QuestionView(form: SyncForm, question: Question) {
    val name = form.file.name
    val (text, stamps) =
        when (question) {
            is Question.Conflict -> {
                val id =
                    if (uploads(question.local, question.remote)) R.string.sync_conflict_local
                    else R.string.sync_conflict_remote
                tr(id, "name" to name) to (question.local to question.remote)
            }
            is Question.Restored -> {
                val id =
                    if (isEmptied(question.local, question.remote)) R.string.sync_emptied
                    else R.string.sync_restored
                tr(id, "name" to name) to (question.local to question.remote)
            }
            is Question.NewerFormat -> {
                Text(
                    tr(
                        R.string.sync_newer_format,
                        "name" to name,
                        "version" to question.remote.version,
                        "supported" to Database.VERSION,
                    ),
                )
                var warning = stringResource(R.string.sync_newer_format_warning)
                if (question.localChanged)
                    warning += stringResource(R.string.sync_newer_format_changes)
                Banner(palette.warning, R.drawable.ic_triangle_alert, warning)
                return
            }
        }
    Text(text)
    Compare(stamps.first, stamps.second)
    Note(stringResource(R.string.sync_backup_note))
}

/** A table with the two versions. */
@Composable
private fun Compare(local: Stamp, remote: Stamp) {
    @Composable
    fun Line(name: String, time: String, count: String, muted: Boolean) {
        val color = if (muted) palette.mutedForeground else palette.foreground
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(name, Modifier.weight(0.7f), color = color, fontSize = 14.sp)
            Text(time, Modifier.weight(1.5f), color = color, fontSize = 14.sp)
            Text(
                count,
                Modifier.weight(0.6f),
                color = color,
                fontSize = 14.sp,
                textAlign = TextAlign.End,
            )
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Line(
            "",
            stringResource(R.string.sync_last_modify),
            stringResource(R.string.sync_count),
            true,
        )
        for ((label, stamp) in
            listOf(R.string.sync_local to local, R.string.sync_remote to remote)) {
            Line(
                stringResource(label),
                timeText(stamp.wordsModify),
                stamp.count?.let { count(it.toInt()) } ?: "-",
                false,
            )
        }
    }
}

// ---- The settings ----

private val METHODS = listOf(Method.OFF, Method.FTP, Method.SFTP, Method.GOOGLE, Method.ONE_DRIVE)
private val ENCRYPTIONS = listOf(Tls.EXPLICIT, Tls.IMPLICIT, Tls.OFF)

@Composable
fun SyncPanel(model: AppModel, options: Options) {
    SidePanel(stringResource(R.string.app_sync_options), { model.panel = null }) {
        Button(
            { model.applyOptions(options) },
            Modifier.fillMaxWidth(),
            enabled = options.changed() != null,
            shape = RoundedCornerShape(8.dp),
        ) {
            Text(stringResource(R.string.options_apply))
        }
        // Methods that this program cannot use are left out, unless they were chosen before.
        val methods = METHODS.filter {
            !it.isCloud || it == options.saved.method || OAuth.isAvailable(options.saved, it)
        }
        Column {
            for (method in methods) {
                RadioRow(
                    options.method == method,
                    { options.chooseMethod(method) },
                    stringResource(methodLabel(method)),
                )
            }
        }
        when (options.method) {
            Method.OFF -> {}
            Method.GOOGLE,
            Method.ONE_DRIVE -> CloudFields(model, options)
            else -> ServerFields(model, options)
        }
        Spacer(Modifier.padding(bottom = 8.dp))
    }
}

private fun methodLabel(method: Method) =
    when (method) {
        Method.OFF -> R.string.options_off
        Method.FTP -> R.string.options_ftp
        Method.SFTP -> R.string.options_sftp
        Method.GOOGLE -> R.string.options_google
        Method.ONE_DRIVE -> R.string.options_onedrive
    }

@Composable
private fun ServerFields(model: AppModel, options: Options) {
    val hostProblem =
        if (options.hostProblem()) stringResource(R.string.options_host_only) else null
    Field(stringResource(R.string.options_host), hostProblem) {
        TextInput(options.host, { options.host = it }, isError = hostProblem != null)
    }
    if (options.method == Method.FTP) {
        Field(stringResource(R.string.options_tls)) {
            Column {
                for ((tls, label) in
                    ENCRYPTIONS.zip(
                        listOf(
                            R.string.options_tls_explicit,
                            R.string.options_tls_implicit,
                            R.string.options_tls_off,
                        ),
                    )) {
                    RadioRow(
                        options.tls == tls,
                        { options.chooseEncryption(tls) },
                        stringResource(label),
                    )
                }
            }
        }
        if (options.tls == Tls.OFF) {
            Banner(
                palette.warning,
                R.drawable.ic_triangle_alert,
                stringResource(R.string.options_tls_off_warning),
            )
        }
    }
    val portProblem =
        if (options.port() == null) stringResource(R.string.options_port_wrong) else null
    Field(stringResource(R.string.options_port), portProblem) {
        TextInput(
            options.port,
            { options.port = it },
            isError = portProblem != null,
            keyboard = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
    }
    Field(stringResource(R.string.options_user)) {
        TextInput(options.user, { options.user = it })
    }
    if (options.method == Method.SFTP) {
        Field(stringResource(R.string.options_login)) {
            Column {
                RadioRow(
                    !options.withKey,
                    { options.withKey = false },
                    stringResource(R.string.options_password),
                )
                RadioRow(
                    options.withKey,
                    { options.withKey = true },
                    stringResource(R.string.options_key_file),
                )
            }
        }
        if (options.withKey) {
            options.keyName?.let { Text(it, fontFamily = FontFamily.Monospace, fontSize = 13.sp) }
            OutlinedButton({ model.request = Request.Key }, shape = RoundedCornerShape(8.dp)) {
                Ic(R.drawable.ic_file_text)
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.options_choose_key))
            }
        }
    }
    val withKey = options.method == Method.SFTP && options.withKey
    Field(stringResource(if (withKey) R.string.options_passphrase else R.string.options_password)) {
        TextInput(options.secret, { options.secret = it }, secret = true)
    }
    val stored = options.draft()?.let { model.secrets.isStored(it.secretName) } == true
    val hint =
        when {
            stored -> R.string.options_secret_stored
            withKey -> R.string.options_passphrase_hint
            else -> R.string.options_secret_missing
        }
    Note(stringResource(hint))
    Field(stringResource(R.string.options_folder)) {
        TextInput(options.folder, { options.folder = it })
    }
    Note(stringResource(R.string.options_folder_note))
}

@Composable
private fun CloudFields(model: AppModel, options: Options) {
    val method = options.method
    val company = if (method == Method.GOOGLE) "Google" else "Microsoft"
    val account = options.saved.cloud(method)?.account?.takeIf { it.id.isNotEmpty() }
    Field(tr(R.string.options_account, "company" to company)) {
        if (account != null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(account.name, Modifier.weight(1f))
                TextButton({ model.logOut(options, method) }) {
                    Text(stringResource(R.string.options_log_out), color = palette.link)
                }
            }
        } else {
            OutlinedButton({ model.logInCloud(method) }, shape = RoundedCornerShape(8.dp)) {
                // Only Microsoft is logged in to in the browser.
                if (method == Method.ONE_DRIVE) {
                    Ic(R.drawable.ic_external_link)
                    Spacer(Modifier.width(8.dp))
                }
                Text(stringResource(logInLabel(method)))
            }
        }
    }
    Field(stringResource(R.string.options_folder)) {
        TextInput(options.folder, { options.folder = it })
    }
    val hint =
        if (method == Method.GOOGLE) R.string.options_folder_google
        else R.string.options_folder_onedrive
    Note(stringResource(hint))
}
