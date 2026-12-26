// The statistics pages: budget, grand total and percentage.
package tw.idv.woofdog.easycashaccount.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.math.BigDecimal
import kotlinx.coroutines.launch
import tw.idv.woofdog.easycashaccount.KINDS
import tw.idv.woofdog.easycashaccount.PERCENT_TABS
import tw.idv.woofdog.easycashaccount.R
import tw.idv.woofdog.easycashaccount.StatsPage
import tw.idv.woofdog.easycashaccount.StatsView
import tw.idv.woofdog.easycashaccount.dateText
import tw.idv.woofdog.easycashaccount.kindRes
import tw.idv.woofdog.easycashaccount.ledger.Date
import tw.idv.woofdog.easycashaccount.ledger.Kind
import tw.idv.woofdog.easycashaccount.ledger.Share
import tw.idv.woofdog.easycashaccount.ledger.Sums
import tw.idv.woofdog.easycashaccount.ledger.dailyRemain
import tw.idv.woofdog.easycashaccount.singleLine

@Composable
fun StatsPane(page: StatsPage) {
    Column(Modifier.fillMaxSize().navigationBarsPadding()) {
        when (val view = page.view) {
            is StatsView.Budget -> Budget(view)
            is StatsView.Total -> Total(view)
            is StatsView.Percent -> Percent(page, view)
        }
    }
}

/** How a column gets its value, which may be missing. */
private class StatColumn(val label: String, val get: (Sums) -> BigDecimal?)

@Composable
private fun Budget(view: StatsView.Budget) {
    val today = Date.today()
    val columns = buildList {
        for (kind in KINDS) add(StatColumn(stringResource(kindRes(kind))) { it[kind] })
        add(StatColumn(stringResource(R.string.stats_remain)) { it.remain })
        view.until?.let { end ->
            add(
                StatColumn(stringResource(R.string.stats_daily)) {
                    dailyRemain(it.remain, today, end)
                },
            )
        }
    }
    val total = stringResource(R.string.stats_total)
    val name = { type: String? -> type?.let(::singleLine) ?: total }
    val value =
        @Composable { sums: Sums, column: StatColumn, modifier: Modifier ->
            val v = column.get(sums)
            if (v == null) Text("-", modifier) else MoneyText(v, modifier)
        }
    val wide = LocalWide.current
    if (wide) {
        Column(Modifier.fillMaxSize().horizontalScroll(rememberScrollState())) {
            Column(Modifier.widthIn(min = 640.dp).verticalScroll(rememberScrollState())) {
                val border = palette.border
                val row = { _: Boolean, background: androidx.compose.ui.graphics.Color ->
                    Modifier.fillMaxWidth()
                        .background(background)
                        .bottomLine(border)
                        .padding(horizontal = 16.dp, vertical = 10.dp)
                }
                Row(row(false, palette.bar)) {
                    Text(
                        stringResource(R.string.column_type),
                        Modifier.width(140.dp),
                        color = palette.mutedForeground,
                    )
                    for (c in columns) {
                        Text(
                            c.label,
                            Modifier.width(120.dp),
                            color = palette.mutedForeground,
                            textAlign = androidx.compose.ui.text.style.TextAlign.End,
                        )
                    }
                }
                for ((type, sums) in view.rows) {
                    val bold = type == null
                    Row(row(bold, if (bold) palette.muted else palette.background)) {
                        Text(
                            name(type),
                            Modifier.width(140.dp),
                            fontWeight = if (bold) FontWeight.SemiBold else null,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        for (c in columns) value(sums, c, Modifier.width(120.dp))
                    }
                }
            }
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        items(view.rows) { (type, sums) ->
            Column(
                Modifier.fillMaxWidth()
                    .background(if (type == null) palette.muted else palette.background)
                    .bottomLine(palette.border)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(
                    name(type),
                    fontSize = 16.sp,
                    fontWeight = if (type == null) FontWeight.SemiBold else FontWeight.Medium,
                )
                for (c in columns) {
                    Row {
                        Text(c.label, Modifier.weight(1f), color = palette.mutedForeground)
                        value(sums, c, Modifier)
                    }
                }
            }
        }
    }
}

@Composable
private fun Total(view: StatsView.Total) {
    Column(
        Modifier.fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp)
            .widthIn(max = 420.dp),
    ) {
        val line =
            @Composable { label: String, bold: Boolean, value: @Composable () -> Unit ->
                Row(
                    Modifier.fillMaxWidth().bottomLine(palette.border).padding(vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        label,
                        Modifier.weight(1f),
                        color = palette.mutedForeground,
                        fontWeight = if (bold) FontWeight.SemiBold else null,
                    )
                    value()
                }
            }
        line(stringResource(R.string.stats_from), false) { Text(dateText(view.from)) }
        line(stringResource(R.string.stats_to), false) { Text(dateText(view.to)) }
        for (kind in KINDS) line(stringResource(kindRes(kind)), false) {
            MoneyText(view.sums[kind])
        }
        line(stringResource(R.string.stats_total), true) {
            MoneyText(view.sums.remain, weight = FontWeight.SemiBold)
        }
    }
}

@Composable
private fun Percent(page: StatsPage, view: StatsView.Percent) {
    val pager = rememberPagerState(page.tab) { PERCENT_TABS.size }
    val scope = rememberCoroutineScope()
    LaunchedEffect(pager) { snapshotFlow { pager.currentPage }.collect { page.tab = it } }
    Pivot(
        PERCENT_TABS.map { stringResource(kindRes(it)) },
        pager.currentPage,
        { scope.launch { pager.animateScrollToPage(it) } },
        small = true,
    )
    HorizontalPager(pager, Modifier.fillMaxSize(), key = { it }) { tab ->
        val shares = view.shares[tab]
        if (shares.isEmpty()) {
            Message(stringResource(R.string.reason_empty), Modifier.fillMaxSize())
        } else {
            Shares(shares, PERCENT_TABS[tab])
        }
    }
}

@Composable
private fun Shares(shares: List<Share>, kind: Kind) {
    val color = if (kind == Kind.EXPENSE) palette.foreground else kindColor(kind)
    LazyColumn(Modifier.fillMaxSize()) {
        items(shares) { share ->
            Column(
                Modifier.fillMaxWidth()
                    .bottomLine(palette.border)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        singleLine(share.typeName),
                        Modifier.weight(1f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    MoneyText(share.money)
                    Text(
                        "${share.percent.toPlainString()}%",
                        Modifier.width(72.dp),
                        textAlign = androidx.compose.ui.text.style.TextAlign.End,
                    )
                }
                // Negative amounts and shares over 100% are possible, but a bar cannot show them.
                val bar = share.percent.toFloat().coerceIn(0f, 100f) / 100f
                LinearProgressIndicator(
                    { bar },
                    Modifier.fillMaxWidth().height(6.dp),
                    color = color,
                    trackColor = palette.muted,
                    drawStopIndicator = {},
                    gapSize = 0.dp,
                )
            }
        }
    }
}
