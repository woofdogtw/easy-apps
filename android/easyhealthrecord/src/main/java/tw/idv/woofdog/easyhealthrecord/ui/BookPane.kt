// The open database: a tab for each kind of record, or why it cannot be shown.
package tw.idv.woofdog.easyhealthrecord.ui

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import tw.idv.woofdog.easyhealthrecord.AppModel
import tw.idv.woofdog.easyhealthrecord.Bar
import tw.idv.woofdog.easyhealthrecord.Book
import tw.idv.woofdog.easyhealthrecord.BookState
import tw.idv.woofdog.easyhealthrecord.DOWNLOAD
import tw.idv.woofdog.easyhealthrecord.KINDS
import tw.idv.woofdog.easyhealthrecord.ListPage
import tw.idv.woofdog.easyhealthrecord.R
import tw.idv.woofdog.easyhealthrecord.RecordMode
import tw.idv.woofdog.easyhealthrecord.brief
import tw.idv.woofdog.easyhealthrecord.count
import tw.idv.woofdog.easyhealthrecord.dateText
import tw.idv.woofdog.easyhealthrecord.exportCsv
import tw.idv.woofdog.easyhealthrecord.health.Access
import tw.idv.woofdog.easyhealthrecord.health.Database
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.kindIcon
import tw.idv.woofdog.easyhealthrecord.kindRes
import tw.idv.woofdog.easyhealthrecord.mealRes
import tw.idv.woofdog.easyhealthrecord.openImport
import tw.idv.woofdog.easyhealthrecord.openRange
import tw.idv.woofdog.easyhealthrecord.openRecord
import tw.idv.woofdog.easyhealthrecord.openSync
import tw.idv.woofdog.easyhealthrecord.saveAs
import tw.idv.woofdog.easyhealthrecord.text
import tw.idv.woofdog.easyhealthrecord.tr
import tw.idv.woofdog.easyhealthrecord.txt

@Composable
fun BookPane(model: AppModel, book: Book) {
    // Beside the files the pane may be too narrow for tables, though the window is wide.
    BoxWithConstraints {
        val wide = LocalWide.current && maxWidth >= 600.dp
        CompositionLocalProvider(LocalWide provides wide) { BookContent(model, book) }
    }
}

@Composable
private fun BookContent(model: AppModel, book: Book) {
    when (val state = book.state) {
        BookState.TooNew -> return TooNew(book)
        is BookState.Failed -> {
            Column(Modifier.fillMaxSize()) {
                Message(
                    state.error.text(),
                    Modifier.weight(1f),
                    title = stringResource(R.string.book_failed),
                ) {
                    OutlinedButton(model::reloadBook, shape = RoundedCornerShape(8.dp)) {
                        Text(stringResource(R.string.book_retry))
                    }
                }
                Spacer(Modifier.navigationBarsPadding())
            }
            return
        }
        else -> {}
    }
    book.stats?.let {
        return StatsPane(it)
    }
    val pager = rememberPagerState(book.tab) { KINDS.size }
    val scope = rememberCoroutineScope()
    LaunchedEffect(pager, book) { snapshotTab(pager, book) }
    Column(Modifier.fillMaxSize()) {
        Pivot(
            KINDS.map { stringResource(kindRes(it)) },
            pager.currentPage,
            { scope.launch { pager.animateScrollToPage(it) } },
            small = true,
            icons = KINDS.map(::kindIcon),
        )
        Notes(model, book)
        Box(Modifier.weight(1f).fillMaxWidth()) {
            val list = book.list
            if (book.state == BookState.Loading) {
                Busy(tr(R.string.book_loading, "count" to count(book.loaded)))
            } else {
                HorizontalPager(
                    pager,
                    Modifier.fillMaxSize(),
                    // A selection belongs to one tab.
                    userScrollEnabled = list?.selected == null && list?.byMonth != true,
                    key = { it },
                ) {
                    book.pages.getOrNull(it)?.let { page -> Records(model, book, page) }
                }
            }
        }
        val (main, more) = commands(model, book)
        CommandBar(
            main,
            more,
            model.expanded == Bar.BOOK,
            { model.expanded = if (it) Bar.BOOK else null },
            lead = if (LocalWide.current) lead(book.list) else null,
        )
    }
}

/** The pager and the model agree on the tab, whichever of them changes it. */
private suspend fun snapshotTab(pager: PagerState, book: Book) = coroutineScope {
    launch {
        snapshotFlow { pager.currentPage }
            .collect {
                if (it != book.tab) {
                    // The tab that is left keeps no selection and no grid of months.
                    book.list?.let { page ->
                        page.selected = null
                        page.byMonth = false
                    }
                }
                book.tab = it
            }
    }
    launch {
        snapshotFlow { book.tab }
            .collect { if (it != pager.currentPage) pager.animateScrollToPage(it) }
    }
}

/** The number of records and the latest values, on the left of the command bar. */
@Composable
private fun lead(page: ListPage?): String? {
    val shown = page?.content?.shown ?: return null
    val last = shown.lastOrNull()?.entry ?: return null
    var latest = brief(page.kind, last.values)
    if (page.kind == Kind.GLUCOSE) latest = "$latest (${stringResource(mealRes(last.meal))})"
    return "${tr(R.string.book_count, "count" to count(shown.size))} · " +
        "${stringResource(R.string.stats_latest)} $latest"
}

/** The strips above the list: read-only files, and the display range. */
@Composable
private fun Notes(model: AppModel, book: Book) {
    if (book.file.info.access == Access.READ_ONLY) {
        Strip(R.drawable.ic_lock, stringResource(R.string.book_read_only)) {
            TextButton({ if (book.isReady) model.saveAs() }) {
                Text(stringResource(R.string.book_upgrade), color = palette.link)
            }
        }
    }
    val range = book.list?.content?.range
    if (range != null) {
        Strip(
            R.drawable.ic_funnel,
            tr(
                R.string.book_range,
                "from" to dateText(range.start),
                "to" to dateText(range.endInclusive),
            ),
        ) {
            IconAction(R.drawable.ic_x, R.string.button_clear) { model.setRange(null) }
        }
    }
}

/** A tab without records: what to do first. */
@Composable
fun Hints(model: AppModel, book: Book, kind: Kind) {
    if (book.locked() != null) {
        return Message(stringResource(R.string.reason_empty), Modifier.fillMaxSize())
    }
    val res = LocalResources.current
    // The records that are already there could get lost by fetching another database.
    Message(
        stringResource(if (book.untouched) R.string.book_hint else R.string.book_hint_changed),
        Modifier.fillMaxSize(),
        icon = kindIcon(kind),
        title = res.getString(noRecordsRes(kind)),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            val shape = RoundedCornerShape(8.dp)
            Button({ model.openRecord(RecordMode.CREATE) }, shape = shape) {
                Text(stringResource(addFirstRes(kind)))
            }
            if (book.untouched) {
                OutlinedButton({ model.openSync() }, shape = shape) {
                    Text(stringResource(R.string.book_sync))
                }
            }
        }
    }
}

private fun noRecordsRes(kind: Kind): Int =
    when (kind) {
        Kind.WEIGHT -> R.string.no_records_weight
        Kind.PRESSURE -> R.string.no_records_pressure
        Kind.GLUCOSE -> R.string.no_records_glucose
    }

private fun addFirstRes(kind: Kind): Int =
    when (kind) {
        Kind.WEIGHT -> R.string.add_first_weight
        Kind.PRESSURE -> R.string.add_first_pressure
        Kind.GLUCOSE -> R.string.add_first_glucose
    }

@Composable
private fun TooNew(book: Book) {
    val context = LocalContext.current
    Column(Modifier.fillMaxSize()) {
        Message(
            stringResource(R.string.update_text),
            Modifier.weight(1f),
            icon = R.drawable.ic_triangle_alert,
            title = stringResource(R.string.update_title),
            iconColor = palette.warning,
        ) {
            for ((label, value) in
                listOf(
                    R.string.update_file to book.file.info.version,
                    R.string.update_program to Database.VERSION,
                )) {
                Row(Modifier.width(280.dp)) {
                    Text(
                        stringResource(label),
                        Modifier.weight(1f),
                        color = palette.mutedForeground,
                    )
                    Text(value.toString())
                }
            }
            Button(
                { context.startActivity(Intent(Intent.ACTION_VIEW, DOWNLOAD.toUri())) },
                shape = RoundedCornerShape(8.dp),
            ) {
                Ic(R.drawable.ic_external_link)
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.update_download))
            }
        }
        Spacer(Modifier.navigationBarsPadding())
    }
}

/** The commands of the bar at the bottom, and those behind "…". */
@Composable
private fun commands(model: AppModel, book: Book): Pair<List<Cmd>, List<Cmd>> {
    val res = LocalResources.current
    val locked = book.locked()
    val page = book.list
    if (page?.selected != null) {
        return listOf(
            Cmd(R.drawable.ic_copy_plus, R.string.command_create_as, locked) {
                model.openRecord(RecordMode.CREATE_AS)
            },
            Cmd(R.drawable.ic_pencil, R.string.command_modify, locked) {
                model.openRecord(RecordMode.MODIFY)
            },
            Cmd(R.drawable.ic_trash, R.string.command_delete, locked) {
                model.openRecord(RecordMode.DELETE)
            },
        ) to emptyList()
    }
    val loading = if (!book.isReady) txt(R.string.reason_loading) else null
    val content = page?.content
    val empty = { isEmpty: Boolean -> loading ?: if (isEmpty) txt(R.string.reason_empty) else null }
    val shown = content?.shown.isNullOrEmpty()
    val none = book.pages.all { it.content.all.isEmpty() }
    // At most four, as the CommandBar of WinRT and the desktop version: the rest behind "…".
    val main =
        listOf(
            Cmd(R.drawable.ic_plus, R.string.command_create, locked) {
                model.openRecord(RecordMode.CREATE)
            },
            Cmd(R.drawable.ic_calendar, R.string.command_month, empty(shown)) {
                model.showMonths(page?.byMonth != true)
            },
            Cmd(R.drawable.ic_funnel, R.string.command_range, empty(none)) { model.openRange() },
            Cmd(R.drawable.ic_refresh_cw, R.string.command_sync, loading) { model.openSync() },
        )
    val more =
        listOf(
            Cmd(R.drawable.ic_import, R.string.command_import, locked) { model.openImport(res) },
            Cmd(R.drawable.ic_save, R.string.command_save_as, loading) { model.saveAs() },
            Cmd(
                R.drawable.ic_file_text,
                R.string.command_export_csv,
                empty(content?.all.isNullOrEmpty()),
            ) {
                model.exportCsv()
            },
            Cmd(R.drawable.ic_chart_column, R.string.command_stats, empty(shown)) {
                model.showStats()
            },
        )
    return main to more
}
