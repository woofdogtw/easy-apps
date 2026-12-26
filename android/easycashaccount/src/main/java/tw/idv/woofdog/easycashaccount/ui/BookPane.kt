// The open database: its transactions and types, or why it cannot be shown.
package tw.idv.woofdog.easycashaccount.ui

import android.content.Intent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.launch
import tw.idv.woofdog.easycashaccount.AppModel
import tw.idv.woofdog.easycashaccount.Bar
import tw.idv.woofdog.easycashaccount.Book
import tw.idv.woofdog.easycashaccount.BookState
import tw.idv.woofdog.easycashaccount.DOWNLOAD
import tw.idv.woofdog.easycashaccount.FindForm
import tw.idv.woofdog.easycashaccount.ItemMode
import tw.idv.woofdog.easycashaccount.KINDS
import tw.idv.woofdog.easycashaccount.ListPage
import tw.idv.woofdog.easycashaccount.R
import tw.idv.woofdog.easycashaccount.StatsPage
import tw.idv.woofdog.easycashaccount.TypeMode
import tw.idv.woofdog.easycashaccount.amount
import tw.idv.woofdog.easycashaccount.dateText
import tw.idv.woofdog.easycashaccount.exportCsv
import tw.idv.woofdog.easycashaccount.kindRes
import tw.idv.woofdog.easycashaccount.ledger.Access
import tw.idv.woofdog.easycashaccount.ledger.Database
import tw.idv.woofdog.easycashaccount.openImport
import tw.idv.woofdog.easycashaccount.openItem
import tw.idv.woofdog.easycashaccount.openRange
import tw.idv.woofdog.easycashaccount.openSync
import tw.idv.woofdog.easycashaccount.openType
import tw.idv.woofdog.easycashaccount.saveAs
import tw.idv.woofdog.easycashaccount.singleLine
import tw.idv.woofdog.easycashaccount.text
import tw.idv.woofdog.easycashaccount.tr
import tw.idv.woofdog.easycashaccount.txt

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
    val top = book.top
    if (top is StatsPage) return StatsPane(top)
    val base = book.pages.size <= 1
    val pager = rememberPagerState(book.tab) { 2 }
    val scope = rememberCoroutineScope()
    LaunchedEffect(pager, book) { snapshotTab(pager, book) }
    Column(Modifier.fillMaxSize()) {
        if (base) {
            Pivot(
                listOf(
                    stringResource(R.string.title_transactions),
                    stringResource(R.string.title_types),
                ),
                pager.currentPage,
                { scope.launch { pager.animateScrollToPage(it) } },
            )
        }
        Notes(model, book, base && book.tab == 1)
        Box(Modifier.weight(1f).fillMaxWidth()) {
            val list = book.list
            when {
                book.state == BookState.Loading ->
                    Busy(tr(R.string.book_loading, "count" to book.loaded))
                base ->
                    HorizontalPager(
                        pager,
                        Modifier.fillMaxSize(),
                        // A selection belongs to one tab.
                        userScrollEnabled = list?.selected == null && list?.byMonth != true,
                        key = { it },
                    ) {
                        if (it == 0) list?.let { page -> Transactions(model, book, page) }
                        else Types(model, book)
                    }
                list != null -> Transactions(model, book, list)
            }
        }
        val (main, more) = commands(model, book)
        CommandBar(
            main,
            more,
            model.expanded == Bar.BOOK,
            { model.expanded = if (it) Bar.BOOK else null },
            lead = if (LocalWide.current && !book.showsTypes) sums(book.list) else null,
        )
    }
}

/** The pager and the model agree on the tab, whichever of them changes it. */
private suspend fun snapshotTab(pager: androidx.compose.foundation.pager.PagerState, book: Book) {
    kotlinx.coroutines.coroutineScope {
        launch {
            androidx.compose.runtime.snapshotFlow { pager.currentPage }.collect { book.tab = it }
        }
        launch {
            androidx.compose.runtime
                .snapshotFlow { book.tab }
                .collect { if (it != pager.currentPage) pager.animateScrollToPage(it) }
        }
    }
}

@Composable
private fun sums(page: ListPage?): String? {
    val content = page?.content ?: return null
    val sums = content.sums
    val parts = mutableListOf(tr(R.string.book_count, "count" to content.shown.size))
    for (kind in KINDS) parts.add("${stringResource(kindRes(kind))} ${amount(sums[kind])}")
    parts.add("${stringResource(R.string.stats_total)} ${amount(sums.remain)}")
    return parts.joinToString(" · ")
}

/** The strips above the list: read-only files, and the display range. */
@Composable
private fun Notes(model: AppModel, book: Book, onTypes: Boolean) {
    if (book.pages.size <= 1 && book.file.info.access == Access.READ_ONLY) {
        Strip(R.drawable.ic_lock, stringResource(R.string.book_read_only)) {
            TextButton({ if (book.isReady) model.saveAs() }) {
                Text(stringResource(R.string.book_upgrade), color = palette.budget)
            }
        }
    }
    val range = book.list?.content?.range
    if (range != null && !onTypes) {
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

@Composable
private fun Types(model: AppModel, book: Book) {
    if (book.types.isEmpty()) {
        return Message(stringResource(R.string.book_no_types), Modifier.fillMaxSize())
    }
    val counts =
        remember(book.base?.content) {
            book.base?.content?.all?.groupingBy { it.entry.typeName }?.eachCount().orEmpty()
        }
    val say = LocalSay.current
    LazyColumn(Modifier.fillMaxSize()) {
        items(book.types, key = { it }) { name ->
            Row(
                Modifier.fillMaxWidth()
                    .clickable {
                        val locked = book.locked()
                        if (locked != null) say(locked) else model.openType(TypeMode.Modify(name))
                    }
                    .bottomLine(palette.border)
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    singleLine(name),
                    Modifier.weight(1f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    tr(R.string.book_count, "count" to (counts[name] ?: 0)),
                    color = palette.mutedForeground,
                )
            }
        }
    }
}

/** An empty database: what to do first. */
@Composable
fun Hints(model: AppModel, book: Book) {
    if (book.locked() != null) {
        return Message(stringResource(R.string.reason_empty), Modifier.fillMaxSize())
    }
    Message(stringResource(R.string.book_hint), Modifier.fillMaxSize()) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            val shape = RoundedCornerShape(8.dp)
            if (book.types.isEmpty()) {
                Button({ model.openType(TypeMode.Create) }, shape = shape) {
                    Text(stringResource(R.string.book_add_types))
                }
            } else {
                Button({ model.openItem(ItemMode.CREATE) }, shape = shape) {
                    Text(stringResource(R.string.book_add_first))
                }
            }
            // What is already there could get lost by fetching another database.
            if (book.untouched) {
                OutlinedButton({ sync(model) }, shape = shape) {
                    Text(stringResource(R.string.book_sync))
                }
            }
        }
    }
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

fun sync(model: AppModel) = model.openSync()

/** The commands of the bar at the bottom, and those behind "…". */
@Composable
private fun commands(model: AppModel, book: Book): Pair<List<Cmd>, List<Cmd>> {
    val res = LocalResources.current
    val locked = book.locked()
    if (book.showsTypes) {
        return listOf(
            Cmd(R.drawable.ic_plus, R.string.command_create_type, locked) {
                model.openType(TypeMode.Create)
            },
        ) to emptyList()
    }
    val page = book.list
    if (page?.selected != null) {
        return listOf(
            Cmd(R.drawable.ic_copy_plus, R.string.command_create_as, locked) {
                model.openItem(ItemMode.CREATE_AS)
            },
            Cmd(R.drawable.ic_pencil, R.string.command_modify, locked) {
                model.openItem(ItemMode.MODIFY)
            },
            Cmd(R.drawable.ic_trash, R.string.command_delete, locked) {
                model.openItem(ItemMode.DELETE)
            },
        ) to emptyList()
    }
    val loading = if (!book.isReady) txt(R.string.reason_loading) else null
    val content = page?.content
    val empty = { all: Boolean ->
        loading
            ?: if ((if (all) content?.all else content?.shown).isNullOrEmpty()) {
                txt(R.string.reason_empty)
            } else null
    }
    val found = book.pages.size > 1
    val stats =
        Cmd(
            R.drawable.ic_chart_column,
            R.string.command_stats,
            empty(false),
            menu =
                listOf(R.string.command_budget, R.string.command_total, R.string.command_percent)
                    .mapIndexed { i, label ->
                        Cmd(R.drawable.ic_chart_column, label) { model.showStats(i) }
                    },
        )
    val main = buildList {
        add(
            Cmd(R.drawable.ic_calendar, R.string.command_month, empty(false)) {
                model.showMonths(page?.byMonth != true)
            },
        )
        if (!found) {
            add(
                Cmd(R.drawable.ic_plus, R.string.command_create, locked) {
                    model.openItem(ItemMode.CREATE)
                },
            )
        }
        add(
            Cmd(R.drawable.ic_search, R.string.command_find, empty(true)) {
                model.form = FindForm()
            },
        )
        if (!found)
            add(Cmd(R.drawable.ic_refresh_cw, R.string.command_sync, loading) { sync(model) })
        add(stats)
    }
    val more = buildList {
        add(Cmd(R.drawable.ic_funnel, R.string.command_range, empty(true)) { model.openRange() })
        if (!found)
            add(
                Cmd(R.drawable.ic_import, R.string.command_import, locked) {
                    model.openImport(res)
                },
            )
        add(Cmd(R.drawable.ic_save, R.string.command_save_as, loading) { model.saveAs() })
        add(
            Cmd(R.drawable.ic_file_text, R.string.command_export_csv, empty(true)) {
                model.exportCsv()
            },
        )
    }
    return main to more
}
