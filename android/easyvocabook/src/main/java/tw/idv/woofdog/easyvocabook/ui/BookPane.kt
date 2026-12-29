// The open book: the practice and the words, the pages that cover them, or why it cannot be shown.
// It follows rust/apps/easyvocabook/src/ui/book.rs.
package tw.idv.woofdog.easyvocabook.ui

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import tw.idv.woofdog.easyvocabook.AppModel
import tw.idv.woofdog.easyvocabook.Bar
import tw.idv.woofdog.easyvocabook.Book
import tw.idv.woofdog.easyvocabook.BookState
import tw.idv.woofdog.easyvocabook.DOWNLOAD
import tw.idv.woofdog.easyvocabook.ListPage
import tw.idv.woofdog.easyvocabook.Page
import tw.idv.woofdog.easyvocabook.QuizPage
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.Tab
import tw.idv.woofdog.easyvocabook.WordMode
import tw.idv.woofdog.easyvocabook.clearPractice
import tw.idv.woofdog.easyvocabook.count
import tw.idv.woofdog.easyvocabook.deleteWord
import tw.idv.woofdog.easyvocabook.exportCsv
import tw.idv.woofdog.easyvocabook.openImport
import tw.idv.woofdog.easyvocabook.openKinds
import tw.idv.woofdog.easyvocabook.openSearch
import tw.idv.woofdog.easyvocabook.openSync
import tw.idv.woofdog.easyvocabook.openWord
import tw.idv.woofdog.easyvocabook.saveAs
import tw.idv.woofdog.easyvocabook.sortRes
import tw.idv.woofdog.easyvocabook.text
import tw.idv.woofdog.easyvocabook.tr
import tw.idv.woofdog.easyvocabook.txt
import tw.idv.woofdog.easyvocabook.vocab.Database
import tw.idv.woofdog.easyvocabook.vocab.SortBy

@Composable
fun BookPane(model: AppModel, book: Book) {
    // Beside the files the pane may be too narrow for tables, though the window is wide.
    BoxWithConstraints {
        val wide = LocalWide.current && maxWidth >= 600.dp
        CompositionLocalProvider(LocalWide provides wide) { BookContent(model, book) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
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
    // While typing, the keyboard takes the place of the command bar.
    val typing = WindowInsets.isImeVisible
    Column(Modifier.fillMaxSize().imePadding()) {
        when (val top = book.pages.lastOrNull()) {
            is Page.Found -> Box(Modifier.weight(1f)) { WordList(model, book, top.page) }
            is Page.Quiz -> Box(Modifier.weight(1f)) { PracticePane(model, book, top.page) }
            is Page.Stats -> Box(Modifier.weight(1f)) { StatsPane(model, book, top.page) }
            null -> Tabs(model, book)
        }
        val (main, more) = commands(model, book)
        if (!typing)
            CommandBar(
                main,
                more,
                model.expanded == Bar.BOOK,
                { model.expanded = if (it) Bar.BOOK else null },
                lead = lead(book),
            )
    }
}

@Composable
private fun androidx.compose.foundation.layout.ColumnScope.Tabs(model: AppModel, book: Book) {
    val pager = rememberPagerState(book.tab.ordinal) { Tab.entries.size }
    val scope = rememberCoroutineScope()
    LaunchedEffect(pager, book) { snapshotTab(model, pager, book) }
    Pivot(
        listOf(stringResource(R.string.tab_practice), stringResource(R.string.tab_words)),
        pager.currentPage,
        { scope.launch { pager.animateScrollToPage(it) } },
        small = true,
        icons = listOf(R.drawable.ic_graduation_cap, R.drawable.ic_book_open_text),
    )
    Box(Modifier.weight(1f).fillMaxWidth()) {
        if (book.state == BookState.Loading) {
            Busy(tr(R.string.book_loading, "count" to count(book.loaded)))
        } else {
            HorizontalPager(
                pager,
                Modifier.fillMaxSize(),
                // A selection and the index belong to the list.
                userScrollEnabled = book.list.selected == null && !book.list.byGroup,
                key = { it },
            ) {
                when (Tab.entries[it]) {
                    Tab.PRACTICE -> PracticePane(model, book, book.quiz)
                    Tab.WORDS ->
                        if (book.words.isEmpty()) Hints(model, book)
                        else WordList(model, book, book.list)
                }
            }
        }
    }
}

/** The pager and the model agree on the tab, whichever of them changes it. */
private suspend fun snapshotTab(model: AppModel, pager: PagerState, book: Book) = coroutineScope {
    launch { snapshotFlow { pager.currentPage }.collect { model.showTab(Tab.entries[it]) } }
    launch {
        snapshotFlow { book.tab }
            .collect { if (it.ordinal != pager.currentPage) pager.animateScrollToPage(it.ordinal) }
    }
}

/** Texts on the left of the command bar. */
@Composable
private fun lead(book: Book): String? {
    if (!book.isReady) return null
    val wide = LocalWide.current
    book.quizPage?.let { page ->
        if (page.question == null) return null
        if (page.count > 0) {
            return tr(R.string.quiz_count, "count" to count(page.count)) +
                " · " +
                tr(R.string.quiz_right_count, "count" to count(page.right))
        }
        val due = tr(R.string.quiz_due, "count" to count(page.due))
        return if (wide) "${tr(R.string.quiz_scope, "count" to count(page.ready))} · $due" else due
    }
    val page = book.listPage ?: return null
    return if (wide) listLead(page) else null
}

@Composable
private fun listLead(page: ListPage): String? {
    val shown = page.content.count
    if (shown == 0 || page.byGroup) return null
    var total = count(page.content.total)
    if (page.isFiltered) total = "${count(shown)} / $total"
    return tr(R.string.book_count, "count" to total) +
        " · " +
        tr(R.string.book_practiced, "count" to count(page.content.practiced))
}

/** A book without words: what to do first. */
@Composable
private fun Hints(model: AppModel, book: Book) {
    val res = LocalResources.current
    // The words that have been there could get lost by fetching another book.
    Message(
        stringResource(if (book.untouched) R.string.book_hint else R.string.book_hint_changed),
        Modifier.fillMaxSize(),
        icon = R.drawable.ic_book_open_text,
        title = stringResource(R.string.book_no_words),
    ) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            val shape = RoundedCornerShape(8.dp)
            Button({ model.openWord(WordMode.CREATE, res) }, shape = shape) {
                Text(stringResource(R.string.book_add_first))
            }
            OutlinedButton({ model.openImport(res) }, shape = shape) {
                Text(stringResource(R.string.command_import))
            }
            if (book.untouched) {
                OutlinedButton({ model.openSync() }, shape = shape) {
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

/** The commands of the bar at the bottom, and those behind "…". */
@Composable
private fun commands(model: AppModel, book: Book): Pair<List<Cmd>, List<Cmd>> {
    val res = LocalResources.current
    val busy = book.locked()
    val reason = { applies: Boolean, id: Int -> busy ?: if (applies) txt(id) else null }
    val empty = reason(book.inScope().isEmpty(), R.string.reason_empty)
    val practiced = book.words.any { it.log.isNotEmpty() }
    val clear =
        Cmd(
            R.drawable.ic_eraser,
            R.string.command_clear_practice,
            reason(!practiced, R.string.reason_no_practice),
        ) {
            model.clearPractice()
        }
    val top = book.pages.lastOrNull()
    val isPage = top != null
    if (top is Page.Stats) {
        val weak =
            Cmd(
                R.drawable.ic_graduation_cap,
                R.string.command_practice_weakest,
                reason(top.page.weakest.isEmpty(), R.string.reason_empty),
            ) {
                model.practiceWeakest()
            }
        return listOf(weak) to listOf(clear)
    }
    book.quizPage?.let { page ->
        return practiceCommands(model, page, isPage, busy, empty, clear)
    }
    val page = book.listPage ?: return emptyList<Cmd>() to emptyList()
    if (page.selected != null) {
        val selection =
            listOfNotNull(
                // A new word would not be on this page.
                if (isPage) null
                else
                    Cmd(R.drawable.ic_copy_plus, R.string.command_create_as, busy) {
                        model.openWord(WordMode.CREATE_AS, res)
                    },
                Cmd(R.drawable.ic_pencil, R.string.command_modify, busy) {
                    model.openWord(WordMode.MODIFY, res)
                },
                Cmd(R.drawable.ic_trash, R.string.command_delete, busy) { model.deleteWord() },
            )
        return selection to emptyList()
    }
    val nothing = reason(page.content.count == 0, R.string.reason_empty)
    val index =
        Cmd(R.drawable.ic_layout_grid, R.string.command_index, nothing) {
            model.showIndex(!page.byGroup)
        }
    val find = Cmd(R.drawable.ic_search, R.string.command_find, empty) { model.openSearch() }
    val sort =
        Cmd(
            R.drawable.ic_arrow_up_down,
            R.string.command_sort,
            nothing,
            menu =
                SortBy.entries.map { by ->
                    val icon =
                        when {
                            page.order.by != by -> 0
                            page.order.descending -> R.drawable.ic_arrow_down
                            else -> R.drawable.ic_arrow_up
                        }
                    Cmd(icon, sortRes(by)) { model.sortBy(by) }
                },
        )
    if (isPage) {
        val practice =
            Cmd(R.drawable.ic_graduation_cap, R.string.command_practice, nothing) {
                model.practiceThese()
            }
        return listOf(index, find, practice) to listOf(sort)
    }
    val main =
        listOf(
            Cmd(R.drawable.ic_plus, R.string.command_create, busy) {
                model.openWord(WordMode.CREATE, res)
            },
            index,
            find,
            Cmd(R.drawable.ic_refresh_cw, R.string.command_sync, busy) { model.openSync() },
        )
    val more =
        listOf(
            sort,
            Cmd(R.drawable.ic_import, R.string.command_import, busy) { model.openImport(res) },
            Cmd(R.drawable.ic_save, R.string.command_save_as, busy) { model.saveAs() },
            Cmd(R.drawable.ic_file_text, R.string.command_export_csv, empty) { model.exportCsv() },
        )
    return main to more
}

private fun practiceCommands(
    model: AppModel,
    page: QuizPage,
    isPage: Boolean,
    busy: tw.idv.woofdog.easyvocabook.Txt?,
    empty: tw.idv.woofdog.easyvocabook.Txt?,
    clear: Cmd,
): Pair<List<Cmd>, List<Cmd>> {
    val skip =
        Cmd(
            R.drawable.ic_skip_forward,
            R.string.command_skip,
            busy ?: if (page.question == null) txt(R.string.reason_no_question) else null,
        ) {
            model.nextQuestion()
        }
    val kinds =
        Cmd(R.drawable.ic_sliders_horizontal, R.string.command_kinds, busy) { model.openKinds() }
    val stats = Cmd(R.drawable.ic_chart_column, R.string.command_stats, empty) { model.showStats() }
    // The four places of the bar, as the CommandBar of WinRT.
    if (isPage) return listOf(skip, kinds, stats) to emptyList()
    val sync = Cmd(R.drawable.ic_refresh_cw, R.string.command_sync, busy) { model.openSync() }
    return listOf(skip, kinds, stats, sync) to listOf(clear)
}
