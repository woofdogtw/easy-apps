// The list of records: a table when every column has room, otherwise the values below the time,
// under names that stay at the top.
package tw.idv.woofdog.easyhealthrecord.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyhealthrecord.AppModel
import tw.idv.woofdog.easyhealthrecord.Book
import tw.idv.woofdog.easyhealthrecord.ListPage
import tw.idv.woofdog.easyhealthrecord.R
import tw.idv.woofdog.easyhealthrecord.RecordMode
import tw.idv.woofdog.easyhealthrecord.Scroll
import tw.idv.woofdog.easyhealthrecord.count
import tw.idv.woofdog.easyhealthrecord.fieldRes
import tw.idv.woofdog.easyhealthrecord.health.Columns
import tw.idv.woofdog.easyhealthrecord.health.Content
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.Month
import tw.idv.woofdog.easyhealthrecord.health.Record
import tw.idv.woofdog.easyhealthrecord.mealRes
import tw.idv.woofdog.easyhealthrecord.momentText
import tw.idv.woofdog.easyhealthrecord.monthName
import tw.idv.woofdog.easyhealthrecord.monthText
import tw.idv.woofdog.easyhealthrecord.openRecord
import tw.idv.woofdog.easyhealthrecord.shortRes
import tw.idv.woofdog.easyhealthrecord.singleLine
import tw.idv.woofdog.easyhealthrecord.tr

/** The padding at each side, which [Columns] counts as its margin. */
private val SIDE = 8.dp

@Composable
fun Records(model: AppModel, book: Book, page: ListPage) {
    val content = page.content
    when {
        content.all.isEmpty() -> Hints(model, book, page.kind)
        content.shown.isEmpty() ->
            Message(stringResource(R.string.book_no_match), Modifier.fillMaxSize())
        page.byMonth -> Months(model, page)
        else -> RecordList(model, page)
    }
}

/** How a tab places its values, decided by its own width. */
private class Layout(val kind: Kind, val table: Columns?, val cell: Dp)

@Composable
private fun RecordList(model: AppModel, page: ListPage) {
    val content = page.content
    val state = page.list
    val scroll = page.scroll
    LaunchedEffect(scroll) {
        if (scroll == null) return@LaunchedEffect
        // Cleared afterwards: clearing it first would cancel this.
        scrollTo(state, content, scroll)
        page.scroll = null
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val room = maxWidth.value
        val table = Columns.table(page.kind, room)
        val cell = Columns.cell(page.kind, room - 2 * 16f)
        val layout = Layout(page.kind, table, cell.dp)
        Column(Modifier.fillMaxSize()) {
            Header(layout)
            val res = LocalResources.current
            FastScroll(
                state,
                label = { row ->
                    Text(
                        res.monthText(content.months[content.monthOf(row)].yearMonth),
                        maxLines = 1,
                    )
                },
            ) {
                LazyColumn(Modifier.fillMaxSize(), state) {
                    for (month in content.months) {
                        stickyHeader(key = "m${month.yearMonth}", contentType = "month") {
                            MonthHeader(month) { model.showMonths(true) }
                        }
                        items(
                            month.range.last - month.range.first + 1,
                            key = { content.shown[month.range.first + it].id },
                            contentType = { "item" },
                        ) {
                            RecordRow(model, page, layout, content.shown[month.range.first + it])
                        }
                    }
                }
            }
        }
    }
}

private suspend fun scrollTo(state: LazyListState, content: Content, scroll: Scroll) {
    when (scroll) {
        Scroll.End -> if (content.rowCount > 0) state.scrollToItem(content.rowCount - 1)
        is Scroll.ToRow -> state.scrollToItem(scroll.row)
        is Scroll.Reveal -> {
            val row = content.rowOf(scroll.id) ?: return
            val visible = state.layoutInfo.visibleItemsInfo
            val end = state.layoutInfo.viewportEndOffset
            val item = visible.firstOrNull { it.index == row }
            when {
                // The header of the month covers the first row.
                item != null &&
                    item.offset > visible.first().size &&
                    item.offset + item.size <= end -> return
                visible.isEmpty() || row <= visible.first().index + 1 ->
                    state.scrollToItem(maxOf(0, row - 1))
                else -> {
                    state.scrollToItem(row)
                    val size = state.layoutInfo.visibleItemsInfo.firstOrNull()?.size ?: 0
                    state.scrollToItem(row, -(end - size))
                }
            }
        }
    }
}

/** The names of the columns, which do not scroll. */
@Composable
private fun Header(layout: Layout) {
    val res = LocalResources.current
    // Like the desktop version: the short names only where the table needs two lines.
    val table = layout.table
    val names =
        layout.kind.fields.map {
            if (table?.twoLines == true) res.getString(shortRes(it)).replace("|", "\n")
            else res.getString(fieldRes(it))
        }
    val meal = if (layout.kind == Kind.GLUCOSE) res.getString(R.string.field_meal) else null
    val label =
        @Composable { text: String, modifier: Modifier, end: Boolean ->
            Text(
                text,
                modifier,
                fontSize = 12.sp,
                lineHeight = 14.sp,
                color = palette.mutedForeground,
                textAlign = if (end) TextAlign.End else TextAlign.Start,
                maxLines = if (table?.twoLines == true) 2 else 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    val box = Modifier.fillMaxWidth().background(palette.bar).bottomLine(palette.border)
    if (table != null) {
        Row(
            box.heightIn(min = 38.dp).padding(horizontal = SIDE),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            label(res.getString(R.string.field_time), Modifier.cell(table.time.dp), false)
            names.forEachIndexed { i, text -> label(text, Modifier.cell(table.values[i].dp), true) }
            if (meal != null) label(meal, Modifier.cell(table.meal!!.dp), false)
            label(
                res.getString(R.string.field_comment),
                Modifier.weight(1f).padding(horizontal = 6.dp),
                false,
            )
        }
        return
    }
    Column(box.padding(horizontal = 16.dp, vertical = 6.dp)) {
        for (line in (names + listOfNotNull(meal)).chunked(Columns.perLine(layout.kind))) {
            Row {
                for (text in line) label(
                    text,
                    Modifier.width(layout.cell).padding(end = 8.dp),
                    false,
                )
            }
        }
    }
}

private fun Modifier.cell(width: Dp) = width(width).padding(horizontal = 6.dp)

@Composable
private fun MonthHeader(month: Month, onClick: () -> Unit) {
    val res = LocalResources.current
    Row(
        Modifier.fillMaxWidth()
            .background(palette.muted)
            .clickable(onClick = onClick)
            .bottomLine(palette.border)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(res.monthText(month.yearMonth), fontWeight = FontWeight.SemiBold)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RecordRow(model: AppModel, page: ListPage, layout: Layout, r: Record) {
    val haptic = LocalHapticFeedback.current
    val selected = page.selected == r.id
    val modifier =
        Modifier.fillMaxWidth()
            .background(if (selected) palette.active else palette.background)
            .combinedClickable(
                onLongClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    model.select(r.id)
                },
                onClick = {
                    if (page.selected != null) model.select(r.id)
                    else model.openRecord(RecordMode.VIEW, r)
                },
            )
            .bottomLine(palette.border)
    val content = page.content
    val values = r.entry.values.mapIndexed { i, v -> content.text(i, v) }
    val meal = if (layout.kind == Kind.GLUCOSE) stringResource(mealRes(r.entry.meal)) else null
    val table = layout.table
    if (table != null) {
        // The widths of the columns are for the text size of the desktop.
        val style = LocalTextStyle.current.copy(fontSize = 14.sp)
        CompositionLocalProvider(LocalTextStyle provides style) {
            Row(
                modifier.heightIn(min = 40.dp).padding(horizontal = SIDE),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // A little smaller, as in narrow rows: the digits of Roboto are wider.
                Text(
                    momentText(r.entry.time),
                    Modifier.cell(table.time.dp),
                    fontSize = 13.sp,
                    softWrap = false,
                    maxLines = 1,
                )
                values.forEachIndexed { i, text ->
                    Text(
                        text,
                        Modifier.cell(table.values[i].dp),
                        textAlign = TextAlign.End,
                        maxLines = 1,
                    )
                }
                if (meal != null) Text(meal, Modifier.cell(table.meal!!.dp), maxLines = 1)
                Text(
                    singleLine(r.entry.comment),
                    Modifier.weight(1f).padding(horizontal = 6.dp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        return
    }
    Column(modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(momentText(r.entry.time), fontSize = 13.sp, color = palette.mutedForeground)
            val comment = singleLine(r.entry.comment)
            if (comment.isNotEmpty()) {
                Text(
                    comment,
                    Modifier.weight(1f),
                    fontSize = 13.sp,
                    color = palette.mutedForeground,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        for (line in (values + listOfNotNull(meal)).chunked(Columns.perLine(layout.kind))) {
            Row(Modifier.padding(top = 2.dp)) {
                for (text in line) {
                    Text(
                        text,
                        Modifier.width(layout.cell).padding(end = 8.dp),
                        fontSize = 16.sp,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

/** The months as a grid; tapping one goes there. */
@Composable
private fun Months(model: AppModel, page: ListPage) {
    val months = page.content.months
    val res = LocalResources.current
    LazyVerticalGrid(
        GridCells.Adaptive(104.dp),
        Modifier.fillMaxSize(),
        page.months,
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        var year = -1
        months.forEachIndexed { i, month ->
            if (month.yearMonth / 100 != year) {
                year = month.yearMonth / 100
                val shown = year
                item(key = "y$shown", span = { GridItemSpan(maxLineSpan) }) {
                    Text(
                        shown.toString(),
                        Modifier.padding(top = 6.dp),
                        color = palette.mutedForeground,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }
            item(key = month.yearMonth) {
                Column(
                    Modifier.height(64.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.muted)
                        .border(1.dp, palette.border, RoundedCornerShape(8.dp))
                        .clickable { model.goToMonth(i) },
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(res.monthName(month.yearMonth))
                    Text(
                        tr(R.string.book_count, "count" to count(month.range.count())),
                        fontSize = 12.sp,
                        color = palette.mutedForeground,
                    )
                }
            }
        }
    }
}
