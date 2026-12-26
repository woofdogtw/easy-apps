// The list of transactions: rows of three lines on a phone, a table when there is room.
package tw.idv.woofdog.easycashaccount.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easycashaccount.AppModel
import tw.idv.woofdog.easycashaccount.Book
import tw.idv.woofdog.easycashaccount.ItemMode
import tw.idv.woofdog.easycashaccount.ListPage
import tw.idv.woofdog.easycashaccount.R
import tw.idv.woofdog.easycashaccount.Scroll
import tw.idv.woofdog.easycashaccount.amount
import tw.idv.woofdog.easycashaccount.dateText
import tw.idv.woofdog.easycashaccount.kindRes
import tw.idv.woofdog.easycashaccount.ledger.Content
import tw.idv.woofdog.easycashaccount.ledger.Kind
import tw.idv.woofdog.easycashaccount.ledger.Month
import tw.idv.woofdog.easycashaccount.ledger.Transaction
import tw.idv.woofdog.easycashaccount.monthName
import tw.idv.woofdog.easycashaccount.monthText
import tw.idv.woofdog.easycashaccount.openItem
import tw.idv.woofdog.easycashaccount.singleLine
import tw.idv.woofdog.easycashaccount.tr

private val DATE_WIDTH = 112.dp
private val TYPE_WIDTH = 90.dp
private val KIND_WIDTH = 64.dp
private val MONEY_WIDTH = 110.dp

@Composable
fun Transactions(model: AppModel, book: Book, page: ListPage) {
    val content = page.content
    when {
        !page.found && content.all.isEmpty() -> Hints(model, book)
        content.shown.isEmpty() ->
            Message(stringResource(R.string.book_no_match), Modifier.fillMaxSize())
        page.byMonth -> Months(model, page)
        else -> TransactionList(model, page)
    }
}

@Composable
private fun TransactionList(model: AppModel, page: ListPage) {
    val wide = LocalWide.current
    val content = page.content
    val state = page.list
    val scroll = page.scroll
    LaunchedEffect(scroll) {
        if (scroll == null) return@LaunchedEffect
        // Cleared afterwards: clearing it first would cancel this.
        scrollTo(state, content, scroll)
        page.scroll = null
    }
    Column(Modifier.fillMaxSize()) {
        if (wide) TableHeader()
        val res = LocalResources.current
        FastScroll(
            state,
            label = { row ->
                Text(res.monthText(content.months[content.monthOf(row)].yearMonth), maxLines = 1)
            },
        ) {
            LazyColumn(Modifier.fillMaxSize(), state) {
                content.months.forEachIndexed { _, month ->
                    stickyHeader(key = "m${month.yearMonth}", contentType = "month") {
                        MonthHeader(month) { model.showMonths(true) }
                    }
                    items(
                        month.range.last - month.range.first + 1,
                        key = { content.shown[month.range.first + it].no },
                        contentType = { "item" },
                    ) {
                        val t = content.shown[month.range.first + it]
                        TransactionRow(model, page, t, wide)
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
            val row = content.rowOf(scroll.no) ?: return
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

@Composable
private fun MonthHeader(month: Month, onClick: () -> Unit) {
    val res = LocalResources.current
    Row(
        Modifier.fillMaxWidth()
            .background(palette.muted)
            .clickable(onClick = onClick)
            .bottomLine(palette.border)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(res.monthText(month.yearMonth), Modifier.weight(1f), fontWeight = FontWeight.SemiBold)
        Text(monthSums(month), fontSize = 13.sp, color = palette.mutedForeground, maxLines = 1)
    }
}

@Composable
private fun monthSums(month: Month): String {
    val res = LocalResources.current
    return listOf(Kind.INCOME, Kind.EXPENSE).joinToString("\u3000") {
        "${res.getString(kindRes(it))} ${amount(month.sums[it])}"
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TransactionRow(model: AppModel, page: ListPage, t: Transaction, wide: Boolean) {
    val haptic = LocalHapticFeedback.current
    val selected = page.selected == t.no
    val modifier =
        Modifier.fillMaxWidth()
            .background(if (selected) palette.active else palette.background)
            .combinedClickable(
                onLongClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    // Search results cannot be changed; there is only something to see.
                    if (page.found) model.openItem(ItemMode.VIEW, t) else model.select(t.no)
                },
                onClick = {
                    if (page.selected != null) model.select(t.no)
                    else model.openItem(ItemMode.VIEW, t)
                },
            )
            .bottomLine(palette.border)
    if (wide) TableRow(t, modifier) else ThreeLines(t, modifier)
}

@Composable
private fun ThreeLines(t: Transaction, modifier: Modifier) {
    val e = t.entry
    Column(modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                singleLine(e.typeName),
                Modifier.weight(1f),
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                stringResource(kindRes(e.kind)),
                Modifier.padding(horizontal = 8.dp)
                    .border(1.dp, palette.border, RoundedCornerShape(10.dp))
                    .padding(horizontal = 7.dp),
                fontSize = 11.sp,
                color = palette.mutedForeground,
            )
            MoneyText(e.money, color = kindColor(e.kind))
        }
        val descript = singleLine(e.descript)
        if (descript.isNotEmpty()) {
            Text(descript, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        val location = singleLine(e.location)
        Text(
            if (location.isEmpty()) dateText(e.date) else "${dateText(e.date)} · $location",
            fontSize = 13.sp,
            color = palette.mutedForeground,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun TableHeader() {
    Row(
        Modifier.fillMaxWidth().background(palette.bar).bottomLine(palette.border).height(38.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val muted = palette.mutedForeground
        val label =
            @Composable { id: Int ->
                Text(stringResource(id), fontSize = 13.sp, color = muted, maxLines = 1)
            }
        Cells(
            { label(R.string.column_date) },
            { label(R.string.column_type) },
            { label(R.string.column_kind) },
            { Row(Modifier.fillMaxWidth(), Arrangement.End) { label(R.string.column_money) } },
            { label(R.string.column_descript) },
            { label(R.string.column_location) },
        )
    }
}

@Composable
private fun TableRow(t: Transaction, modifier: Modifier) {
    val e = t.entry
    Row(modifier.height(40.dp), verticalAlignment = Alignment.CenterVertically) {
        val cell =
            @Composable { text: String ->
                Text(text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        Cells(
            { cell(dateText(e.date)) },
            { cell(singleLine(e.typeName)) },
            { Text(stringResource(kindRes(e.kind)), color = kindColor(e.kind), maxLines = 1) },
            { MoneyText(e.money, Modifier.fillMaxWidth()) },
            { cell(singleLine(e.descript)) },
            { cell(singleLine(e.location)) },
        )
    }
}

@Composable
private fun RowScope.Cells(
    date: @Composable () -> Unit,
    type: @Composable () -> Unit,
    kind: @Composable () -> Unit,
    money: @Composable () -> Unit,
    descript: @Composable () -> Unit,
    location: @Composable () -> Unit,
) {
    val fixed =
        @Composable { width: Dp, content: @Composable () -> Unit ->
            Row(Modifier.width(width).padding(horizontal = 8.dp)) { content() }
        }
    Row(Modifier.width(8.dp)) {}
    fixed(DATE_WIDTH, date)
    fixed(TYPE_WIDTH, type)
    fixed(KIND_WIDTH, kind)
    fixed(MONEY_WIDTH, money)
    Row(Modifier.weight(0.58f).padding(horizontal = 8.dp)) { descript() }
    Row(Modifier.weight(0.42f).padding(horizontal = 8.dp)) { location() }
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
        contentPadding = androidx.compose.foundation.layout.PaddingValues(16.dp),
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
                        tr(R.string.book_count, "count" to month.range.count()),
                        fontSize = 12.sp,
                        color = palette.mutedForeground,
                    )
                }
            }
        }
    }
}
