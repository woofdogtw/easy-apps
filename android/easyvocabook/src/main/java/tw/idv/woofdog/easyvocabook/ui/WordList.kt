// The list of words: a table when every column has room, otherwise two lines for each word, under
// the headers of their groups. It follows rust/apps/easyvocabook/src/ui/list.rs.
package tw.idv.woofdog.easyvocabook.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyvocabook.AppModel
import tw.idv.woofdog.easyvocabook.Book
import tw.idv.woofdog.easyvocabook.Content
import tw.idv.woofdog.easyvocabook.ListPage
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.Scroll
import tw.idv.woofdog.easyvocabook.badge
import tw.idv.woofdog.easyvocabook.count
import tw.idv.woofdog.easyvocabook.groupText
import tw.idv.woofdog.easyvocabook.meanings
import tw.idv.woofdog.easyvocabook.openView
import tw.idv.woofdog.easyvocabook.percent
import tw.idv.woofdog.easyvocabook.tr
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.SortBy
import tw.idv.woofdog.easyvocabook.vocab.Word
import tw.idv.woofdog.easyvocabook.vocab.skill

/** The padding of a cell. */
private val CELL = 8.dp

/** The widths of the columns of the table, as in rust/apps/easyvocabook/src/ui/columns.rs. */
private class Columns(
    val word: Dp,
    val reading: Dp,
    val cls: Dp,
    val meaning: Dp,
    val companion: Dp,
    val skill: Dp,
) {
    companion object {
        private const val MARGIN = 16f
        private val LEAST = listOf(110f, 100f, 50f, 120f, 92f, 76f)

        /** `null` when the table does not fit. */
        fun table(room: Float): Columns? {
            val rest = room - MARGIN - LEAST.sum()
            if (rest < 0) return null
            val more = kotlin.math.floor(rest / 4)
            return Columns(
                (LEAST[0] + more).dp,
                (LEAST[1] + more).dp,
                LEAST[2].dp,
                (LEAST[3] + rest - 3 * more).dp,
                (LEAST[4] + more).dp,
                LEAST[5].dp,
            )
        }
    }
}

@Composable
fun WordList(model: AppModel, book: Book, page: ListPage) {
    Column(Modifier.fillMaxSize()) {
        Filter(model, page)
        Box(Modifier.weight(1f).fillMaxWidth()) {
            when {
                page.content.count == 0 -> Nothing(model, page)
                page.byGroup -> Index(model, book.language, page)
                else -> Words(model, book, page)
            }
        }
    }
}

/** A box that quickly narrows the list, and how many words were found. */
@Composable
private fun Filter(model: AppModel, page: ListPage) {
    Row(
        Modifier.fillMaxWidth()
            .background(if (page.scope != null) palette.active else palette.background)
            .bottomLine(palette.border)
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        page.scope?.let {
            Text(
                tr(R.string.book_found, "count" to count(it.size)),
                Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        OutlinedTextField(
            page.filter,
            model::setFilter,
            Modifier.weight(1f).heightIn(min = 48.dp),
            singleLine = true,
            placeholder = { Text(stringResource(R.string.book_filter), fontSize = 14.sp) },
            leadingIcon = { Ic(R.drawable.ic_list_filter, null, Modifier.size(18.dp)) },
            trailingIcon =
                if (page.filter.isNotEmpty()) {
                    {
                        IconButton({ model.setFilter("") }) {
                            Ic(R.drawable.ic_x, stringResource(R.string.book_clear_filter))
                        }
                    }
                } else null,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            shape = RoundedCornerShape(8.dp),
        )
    }
}

@Composable
private fun Nothing(model: AppModel, page: ListPage) {
    if (!page.isFiltered) {
        return Message(stringResource(R.string.book_no_match), Modifier.fillMaxSize())
    }
    Message(
        tr(R.string.book_no_filter_match, "text" to page.filter.trim()),
        Modifier.fillMaxSize(),
    ) {
        OutlinedButton({ model.setFilter("") }, shape = RoundedCornerShape(8.dp)) {
            Text(stringResource(R.string.book_clear_filter))
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Words(model: AppModel, book: Book, page: ListPage) {
    val content = page.content
    val state = page.list
    val scroll = page.scroll
    val language = book.language
    LaunchedEffect(scroll) {
        if (scroll == null) return@LaunchedEffect
        // Cleared afterwards: clearing it first would cancel this.
        scrollTo(state, content, scroll)
        page.scroll = null
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val table = Columns.table(maxWidth.value)
        Column(Modifier.fillMaxSize()) {
            if (table != null) Header(model, page, table)
            val res = LocalResources.current
            FastScroll(
                state,
                label = { row ->
                    val group = content.sections[content.groupOf(row)].group
                    NativeText(res.groupText(group, language), language, maxLines = 1)
                },
            ) {
                LazyColumn(Modifier.fillMaxSize(), state) {
                    content.sections.forEachIndexed { i, section ->
                        stickyHeader(key = "g$i", contentType = "group") {
                            GroupHeader(model, book, section.group)
                        }
                        items(
                            section.words.size,
                            key = { section.words[it].id },
                            contentType = { 0 },
                        ) {
                            WordRow(model, page, section.words[it], language, table)
                        }
                    }
                }
            }
        }
    }
}

private suspend fun scrollTo(state: LazyListState, content: Content, scroll: Scroll) {
    when (scroll) {
        Scroll.Top -> state.scrollToItem(0)
        is Scroll.ToRow -> state.scrollToItem(scroll.row)
        is Scroll.Reveal -> {
            val row = content.rowOf(scroll.id) ?: return
            val visible = state.layoutInfo.visibleItemsInfo
            val end = state.layoutInfo.viewportEndOffset
            val item = visible.firstOrNull { it.index == row }
            when {
                // The header of the group covers the first row.
                item != null &&
                    item.offset > visible.first().size &&
                    item.offset + item.size <= end -> return
                visible.isEmpty() || row <= visible.first().index + 1 ->
                    state.scrollToItem(maxOf(0, row - 1))
                else -> {
                    state.scrollToItem(row)
                    // Not the first visible item, which may be a sticky header.
                    val size =
                        state.layoutInfo.visibleItemsInfo.firstOrNull { it.index == row }?.size ?: 0
                    state.scrollToItem(row, -(end - size))
                }
            }
        }
    }
}

/** The names of the columns, which do not scroll. Some of them sort the list. */
@Composable
private fun Header(model: AppModel, page: ListPage, table: Columns) {
    val order = page.order
    val plain =
        @Composable { label: Int, width: Dp ->
            Text(
                stringResource(label),
                Modifier.width(width).padding(horizontal = CELL),
                fontSize = 12.sp,
                color = palette.mutedForeground,
                maxLines = 1,
            )
        }
    val sorted =
        @Composable { by: SortBy, label: Int, width: Dp, end: Boolean ->
            val current = order.by == by
            Row(
                Modifier.width(width)
                    .fillMaxHeight()
                    .clickable { model.sortBy(by) }
                    .padding(horizontal = CELL),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = if (end) Arrangement.End else Arrangement.Start,
            ) {
                Text(
                    stringResource(label),
                    fontSize = 12.sp,
                    color = if (current) palette.foreground else palette.mutedForeground,
                    maxLines = 1,
                )
                if (current) {
                    Ic(
                        if (order.descending) R.drawable.ic_arrow_down else R.drawable.ic_arrow_up,
                        null,
                        Modifier.padding(start = 2.dp).size(12.dp),
                    )
                }
            }
        }
    Row(
        Modifier.fillMaxWidth().height(38.dp).background(palette.bar).bottomLine(palette.border),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        sorted(SortBy.WORD, R.string.field_word, table.word, false)
        plain(R.string.field_reading, table.reading)
        sorted(SortBy.CLASS, R.string.field_kind, table.cls, false)
        plain(R.string.field_meaning, table.meaning)
        plain(R.string.field_companion, table.companion)
        sorted(SortBy.SKILL, R.string.field_skill, table.skill, true)
    }
}

@Composable
private fun GroupHeader(
    model: AppModel,
    book: Book,
    group: tw.idv.woofdog.easyvocabook.vocab.Group,
) {
    val res = LocalResources.current
    NativeText(
        res.groupText(group, book.language),
        book.language,
        Modifier.fillMaxWidth()
            .background(palette.muted)
            .clickable { model.showIndex(true) }
            .bottomLine(palette.border)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        fontWeight = FontWeight.SemiBold,
    )
}

/** The form that is learned together with the word. */
private fun companion(word: Word, language: Language): String {
    val form = language.companion(word.entry.cls)?.let { word.entry.form(it) } ?: return ""
    return form.value.ifEmpty { form.reading }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun WordRow(
    model: AppModel,
    page: ListPage,
    word: Word,
    language: Language,
    table: Columns?,
) {
    val res = LocalResources.current
    val haptic = LocalHapticFeedback.current
    val selected = page.selected == word.id
    val e = word.entry
    val modifier =
        Modifier.fillMaxWidth()
            .background(if (selected) palette.active else palette.background)
            .combinedClickable(
                onLongClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    model.select(word.id)
                },
                onClick = {
                    if (page.selected != null) model.select(word.id) else model.openView(word.id)
                },
            )
            .bottomLine(palette.border)
    val muted = palette.mutedForeground
    if (table != null) {
        Row(modifier.heightIn(min = 40.dp), verticalAlignment = Alignment.CenterVertically) {
            val cell = { width: Dp -> Modifier.width(width).padding(horizontal = CELL) }
            NativeText(e.word, language, cell(table.word), maxLines = 1)
            NativeText(e.reading, language, cell(table.reading), maxLines = 1)
            Box(cell(table.cls)) { Badge(res.badge(word, language)) }
            Text(
                res.meanings(e.meanings),
                cell(table.meaning),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            NativeText(companion(word, language), language, cell(table.companion), maxLines = 1)
            Text(percent(skill(word.log)), cell(table.skill), textAlign = TextAlign.End)
        }
        return
    }
    Column(
        modifier.padding(start = 16.dp, end = 16.dp, top = 7.dp, bottom = 7.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                Modifier.weight(1f),
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                NativeText(e.word, language, Modifier.widthIn(max = 220.dp), 17.sp, maxLines = 1)
                NativeText(e.reading, language, color = muted, maxLines = 1)
            }
            Badge(res.badge(word, language))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                res.meanings(e.meanings),
                Modifier.weight(1f),
                color = muted,
                fontSize = 14.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            val note =
                if (page.order.by == SortBy.SKILL) percent(skill(word.log))
                else companion(word, language)
            NativeText(note, language, Modifier.widthIn(max = 150.dp), 14.sp, muted, 1)
        }
    }
}

/** The groups as tiles; tapping one goes there. */
@Composable
private fun Index(model: AppModel, language: Language, page: ListPage) {
    val res = LocalResources.current
    LazyVerticalGrid(
        GridCells.Adaptive(120.dp),
        Modifier.fillMaxSize(),
        page.tiles,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        itemsIndexed(page.content.sections) { i, section ->
            Column(
                Modifier.height(60.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .border(1.dp, palette.border, RoundedCornerShape(8.dp))
                    .clickable { model.goToGroup(i) }
                    .padding(horizontal = 12.dp),
                verticalArrangement = Arrangement.Center,
            ) {
                NativeText(
                    res.groupText(section.group, language),
                    language = language,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
                Text(
                    tr(R.string.book_count, "count" to count(section.words.size)),
                    fontSize = 12.sp,
                    color = palette.mutedForeground,
                )
            }
        }
    }
}
