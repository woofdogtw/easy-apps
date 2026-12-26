// The whole screen: the top bar, one or two panes, and what lies in front of them.
package tw.idv.woofdog.easycashaccount.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.browser.customtabs.CustomTabsIntent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.NavigationDrawerItemDefaults
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.net.toUri
import kotlinx.coroutines.launch
import tw.idv.woofdog.easycashaccount.AppModel
import tw.idv.woofdog.easycashaccount.BookState
import tw.idv.woofdog.easycashaccount.KINDS
import tw.idv.woofdog.easycashaccount.Options
import tw.idv.woofdog.easycashaccount.Panel
import tw.idv.woofdog.easycashaccount.R
import tw.idv.woofdog.easycashaccount.Request
import tw.idv.woofdog.easycashaccount.StatsPage
import tw.idv.woofdog.easycashaccount.StatsView
import tw.idv.woofdog.easycashaccount.authorizedGoogle
import tw.idv.woofdog.easycashaccount.backupInto
import tw.idv.woofdog.easycashaccount.backupTo
import tw.idv.woofdog.easycashaccount.copyKey
import tw.idv.woofdog.easycashaccount.descript
import tw.idv.woofdog.easycashaccount.dismiss
import tw.idv.woofdog.easycashaccount.exportCsvTo
import tw.idv.woofdog.easycashaccount.kindRes
import tw.idv.woofdog.easycashaccount.ledger.Access
import tw.idv.woofdog.easycashaccount.ledger.CsvLabels
import tw.idv.woofdog.easycashaccount.restoreFrom
import tw.idv.woofdog.easycashaccount.syncConfig
import tw.idv.woofdog.easycashaccount.tr

/** Below this width only one pane is shown. */
private val WIDE = 600.dp

@Composable
fun App(model: AppModel) {
    val locale = LocalConfiguration.current.locales[0]
    SideEffect { model.setLocale(locale) }
    BoxWithConstraints(Modifier.fillMaxSize().background(palette.background)) {
        val wide = maxWidth >= WIDE
        SideEffect { model.wide = wide }
        val snackbar = remember { SnackbarHostState() }
        val res = LocalResources.current
        val scope = rememberCoroutineScope()
        LaunchedEffect(model, res) {
            model.messages.collect { scope.launch { snackbar.showSnackbar(it.resolve(res)) } }
        }
        val drawer = rememberDrawerState(DrawerValue.Closed)
        Files(model)
        CompositionLocalProvider(LocalWide provides wide, LocalSay provides model::say) {
            ModalNavigationDrawer(
                drawerContent = {
                    Menu { panel ->
                        scope.launch { drawer.close() }
                        model.panel = panel
                    }
                },
                drawerState = drawer,
                // The left edge is the back gesture of the system, and the pages are swiped too.
                gesturesEnabled = drawer.isOpen,
            ) {
                Main(model, wide) { scope.launch { drawer.open() } }
            }
            Overlays(model)
            SnackbarHost(
                snackbar,
                Modifier.align(if (wide) Alignment.BottomEnd else Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(start = 12.dp, end = 12.dp, bottom = 62.dp)
                    .then(if (wide) Modifier.widthIn(max = 420.dp) else Modifier.fillMaxWidth()),
            )
        }
        BackHandler(drawer.isOpen) { scope.launch { drawer.close() } }
        BackHandler(!drawer.isOpen && model.form == null && model.canGoBack()) { model.goBack() }
        val form = model.form
        BackHandler(form != null) { form?.let(model::dismiss) }
    }
}

@Composable
private fun Main(model: AppModel, wide: Boolean, openMenu: () -> Unit) {
    Column(Modifier.fillMaxSize()) {
        TitleBar(model, openMenu)
        val book = model.book
        Row(Modifier.weight(1f).fillMaxWidth()) {
            if (wide) {
                Box(Modifier.width(300.dp).fillMaxHeight()) { FilesPane(model) }
                VerticalDivider(color = palette.border)
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    if (book != null) {
                        key(book) { BookPane(model, book) }
                    } else {
                        Column {
                            Message(stringResource(R.string.files_choose), Modifier.weight(1f))
                            Spacer(Modifier.navigationBarsPadding())
                        }
                    }
                }
            } else if (book != null) {
                key(book) { BookPane(model, book) }
            } else {
                FilesPane(model)
            }
        }
    }
}

@Composable
private fun TitleBar(model: AppModel, openMenu: () -> Unit) {
    val picked = model.picked
    val selected = model.book?.list?.selected
    when {
        picked != null ->
            TopBar(tr(R.string.files_picked, "count" to picked.size)) {
                IconAction(R.drawable.ic_x, R.string.tip_cancel_selection) {
                    model.pickFiles(false)
                }
            }
        selected != null ->
            TopBar(stringResource(R.string.book_picked)) {
                IconAction(R.drawable.ic_x, R.string.tip_cancel_selection) { model.select(null) }
            }
        else ->
            TopBar(title(model)) {
                IconAction(R.drawable.ic_menu, R.string.app_menu, openMenu)
                if (model.canGoUp())
                    IconAction(R.drawable.ic_arrow_left, R.string.app_back) {
                        model.goUp()
                    }
            }
    }
}

@Composable
private fun title(model: AppModel): String {
    val book = model.book ?: return stringResource(R.string.title_files)
    val res = LocalResources.current
    val top = book.top
    if (top is StatsPage) {
        return stringResource(
            when (top.view) {
                is StatsView.Budget -> R.string.title_budget
                is StatsView.Total -> R.string.title_total
                is StatsView.Percent -> R.string.title_percent
            },
        )
    }
    val list = book.list
    val title =
        when {
            list != null && list.found ->
                tr(R.string.title_found, "count" to list.content.shown.size)
            book.state == BookState.TooNew -> return book.file.name
            else -> res.descript(book.file.info.descript)
        }
    return if (book.file.info.access == Access.READ_ONLY) {
        "$title ${stringResource(R.string.app_read_only)}"
    } else {
        title
    }
}

/** The navigation drawer: the same three items as the desktop version. */
@Composable
private fun Menu(open: (Panel) -> Unit) {
    ModalDrawerSheet(
        Modifier.width(300.dp),
        drawerContainerColor = palette.background,
        drawerShape = androidx.compose.foundation.shape.RoundedCornerShape(0.dp),
    ) {
        Row(
            Modifier.fillMaxWidth()
                .statusBarsPadding()
                .bottomLine(palette.border)
                .padding(18.dp, 22.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Logo(34.dp)
            Column(Modifier.padding(start = 14.dp)) {
                Text(stringResource(R.string.app_name), fontWeight = FontWeight.SemiBold)
                Text(
                    tr(R.string.app_version, "version" to versionName()),
                    fontSize = 13.sp,
                    color = palette.mutedForeground,
                )
            }
        }
        Spacer(Modifier.size(8.dp))
        for ((panel, icon, label) in
            listOf(
                Triple(Panel.SYNC, R.drawable.ic_settings, R.string.app_sync_options),
                Triple(Panel.LOOK, R.drawable.ic_palette, R.string.app_look),
                Triple(Panel.ABOUT, R.drawable.ic_info, R.string.app_about),
            )) {
            NavigationDrawerItem(
                label = { Text(stringResource(label), fontSize = 16.sp) },
                selected = false,
                onClick = { open(panel) },
                icon = { Ic(icon) },
                modifier = Modifier.padding(NavigationDrawerItemDefaults.ItemPadding),
                colors =
                    NavigationDrawerItemDefaults.colors(
                        unselectedTextColor = palette.foreground,
                        unselectedIconColor = palette.foreground,
                    ),
            )
        }
    }
}

/** Opens the file screens of the system that the model asks for. */
@Composable
private fun Files(model: AppModel) {
    val res = LocalResources.current
    val labels = {
        val columns =
            listOf(
                R.string.column_no,
                R.string.column_date,
                R.string.column_type,
                R.string.column_kind,
                R.string.column_money,
                R.string.column_descript,
                R.string.column_location,
            )
        CsvLabels(columns.map(res::getString), KINDS.map { res.getString(kindRes(it)) })
    }
    val take = { model.pending.also { model.pending = null } }
    val createDb =
        rememberLauncherForActivityResult(
            ActivityResultContracts.CreateDocument("application/octet-stream"),
        ) { uri: Uri? ->
            val request = take() as? Request.BackupOne
            if (uri != null && request != null) model.backupTo(uri, request.file)
        }
    val createCsv =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) {
            uri: Uri? ->
            val request = take() as? Request.ExportCsv
            if (uri != null && request != null) model.exportCsvTo(uri, labels())
        }
    val folder =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
            val request = take() as? Request.BackupMany
            if (uri != null && request != null) model.backupInto(uri, request.files)
        }
    val open =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) {
            uris: List<Uri> ->
            if (take() == Request.Restore && uris.isNotEmpty()) model.restoreFrom(uris)
        }
    val key =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
            val options = model.options
            if (take() == Request.Key && uri != null && options != null) model.copyKey(uri, options)
        }
    val authorize =
        rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
            val request = take() as? Request.Authorize
            if (request != null) model.authorizedGoogle(it, request.next)
        }
    val context = LocalContext.current
    val page = model.loginPage
    LaunchedEffect(page) {
        if (page == null) return@LaunchedEffect
        model.loginPage = null
        // In the task of the program, which can close it when the login is done.
        try {
            CustomTabsIntent.Builder().build().launchUrl(context, page.toUri())
        } catch (_: ActivityNotFoundException) {}
    }
    val url = model.openUrl
    LaunchedEffect(url) {
        if (url == null) return@LaunchedEffect
        model.openUrl = null
        try {
            context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
        } catch (_: ActivityNotFoundException) {}
    }
    val request = model.request
    LaunchedEffect(request) {
        if (request == null) return@LaunchedEffect
        // Only once, even if the screen is made again while the system shows its own.
        model.request = null
        model.pending = request
        when (request) {
            is Request.BackupOne -> createDb.launch(request.file.name)
            is Request.BackupMany -> folder.launch(null)
            Request.Restore -> open.launch(arrayOf("*/*"))
            is Request.ExportCsv -> createCsv.launch(request.name)
            Request.Key -> key.launch(arrayOf("*/*"))
            is Request.Authorize ->
                authorize.launch(IntentSenderRequest.Builder(request.sender).build())
        }
    }
}

@Composable
fun versionName(): String {
    val context = androidx.compose.ui.platform.LocalContext.current
    return remember {
        context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: ""
    }
}

/** Forms and panels, in front of everything else. */
@Composable
private fun Overlays(model: AppModel) {
    when (model.panel) {
        Panel.SYNC -> {
            val options = remember { Options(model.syncConfig) }
            // The key file comes back from a screen of the system.
            DisposableEffect(options) {
                model.options = options
                onDispose { if (model.options === options) model.options = null }
            }
            SyncPanel(model, options)
        }
        Panel.LOOK -> LookPanel(model)
        Panel.ABOUT -> AboutPanel(model)
        Panel.LICENSES -> LicensesPanel(model)
        null -> {}
    }
    model.form?.let { FormView(model, it) }
}
