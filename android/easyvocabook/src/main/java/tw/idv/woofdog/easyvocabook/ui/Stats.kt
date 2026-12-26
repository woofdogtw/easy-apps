// How well the words are known: a row for each class, and the weakest words. It follows
// rust/apps/easyvocabook/src/ui/stats.rs.
package tw.idv.woofdog.easyvocabook.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyvocabook.AppModel
import tw.idv.woofdog.easyvocabook.Book
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.StatsPage
import tw.idv.woofdog.easyvocabook.count
import tw.idv.woofdog.easyvocabook.groupText
import tw.idv.woofdog.easyvocabook.meanings
import tw.idv.woofdog.easyvocabook.openView
import tw.idv.woofdog.easyvocabook.percent
import tw.idv.woofdog.easyvocabook.vocab.Group
import tw.idv.woofdog.easyvocabook.vocab.Summary

@Composable
fun StatsPane(model: AppModel, book: Book, page: StatsPage) {
    val res = LocalResources.current
    val language = book.language
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 12.dp)) {
        Cells(
            stringResource(R.string.field_kind),
            listOf(
                stringResource(R.string.stats_words),
                stringResource(R.string.stats_practiced),
                stringResource(R.string.stats_due),
                stringResource(R.string.field_skill),
            ),
            palette.mutedForeground,
            null,
            13.sp,
        )
        SummaryRow(stringResource(R.string.stats_all), page.all, FontWeight.SemiBold)
        for ((cls, summary) in page.classes) {
            SummaryRow(res.groupText(Group.OfClass(cls), language), summary)
        }
        if (page.weakest.isEmpty()) return@Column
        Text(
            stringResource(R.string.stats_weakest),
            Modifier.padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 8.dp),
            fontSize = 18.sp,
            fontWeight = FontWeight.Medium,
        )
        val ids = page.weakest.map { it.first.id }
        for ((word, skill) in page.weakest) {
            Row(
                Modifier.fillMaxWidth()
                    .clickable { model.openView(word.id, ids) }
                    .bottomLine(palette.border)
                    .padding(horizontal = 16.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                NativeText(word.entry.word, language, Modifier.fillMaxWidth(0.32f), maxLines = 1)
                Text(
                    res.meanings(word.entry.meanings),
                    Modifier.weight(1f).padding(horizontal = 12.dp),
                    color = palette.mutedForeground,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(percent(skill))
            }
        }
    }
}

/** A name and four numbers; a bar of the skill follows them where there is room. */
@Composable
private fun Cells(
    name: String,
    values: List<String>,
    color: Color,
    weight: FontWeight?,
    size: androidx.compose.ui.unit.TextUnit = 15.sp,
    bar: (@Composable () -> Unit)? = null,
) {
    val wide = LocalWide.current
    Row(
        Modifier.fillMaxWidth()
            .bottomLine(palette.border)
            .padding(horizontal = 16.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            name,
            Modifier.weight(1f),
            color = color,
            fontSize = size,
            fontWeight = weight,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        for (v in values) {
            Text(
                v,
                Modifier.weight(if (wide) 0.5f else 0.6f),
                color = color,
                fontSize = size,
                fontWeight = weight,
                textAlign = TextAlign.End,
                maxLines = 1,
            )
        }
        if (wide) {
            Box(Modifier.weight(1f).padding(start = 16.dp)) { bar?.invoke() }
        }
    }
}

@Composable
private fun SummaryRow(name: String, summary: Summary, weight: FontWeight? = null) {
    val skill = summary.skill()
    Cells(
        name,
        listOf(
            count(summary.words),
            count(summary.practiced),
            count(summary.due),
            percent(skill),
        ),
        palette.foreground,
        weight,
    ) {
        Box(
            Modifier.fillMaxWidth()
                .height(8.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(palette.muted),
        ) {
            Box(
                Modifier.fillMaxHeight()
                    .fillMaxWidth((skill ?: 0.0).toFloat())
                    .background(palette.link),
            )
        }
    }
}
