// The statistics page: the extremes and the average of every value, and a chart of one of them.
package tw.idv.woofdog.easyhealthrecord.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyhealthrecord.R
import tw.idv.woofdog.easyhealthrecord.StatsPage
import tw.idv.woofdog.easyhealthrecord.count
import tw.idv.woofdog.easyhealthrecord.dateText
import tw.idv.woofdog.easyhealthrecord.fieldRes
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.MAX_DOTS
import tw.idv.woofdog.easyhealthrecord.health.Moment
import tw.idv.woofdog.easyhealthrecord.health.Numbers
import tw.idv.woofdog.easyhealthrecord.health.Place
import tw.idv.woofdog.easyhealthrecord.health.Scale
import tw.idv.woofdog.easyhealthrecord.health.Subject
import tw.idv.woofdog.easyhealthrecord.health.Summary
import tw.idv.woofdog.easyhealthrecord.mealRes
import tw.idv.woofdog.easyhealthrecord.momentText
import tw.idv.woofdog.easyhealthrecord.tr

private val CHART_HEIGHT = 220.dp
/** The room for the numbers on the left. */
private val LEFT = 44.dp
/** The room for the dates below. */
private val BOTTOM = 24.dp
/** The room for the values of the tapped point. */
private val TOP = 28.dp
/** The space between the outer points and the edges. */
private val INSET = 10.dp

@Composable
fun StatsPane(page: StatsPage) {
    val rows = page.summaries
    val charted = charted(page)
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            FlowRow(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                val muted = palette.mutedForeground
                Text("${stringResource(R.string.stats_from)} ${dateText(page.from)}", color = muted)
                Text("${stringResource(R.string.stats_to)} ${dateText(page.to)}", color = muted)
                Text(tr(R.string.book_count, "count" to count(page.count)), color = muted)
            }
            TableHeader(page.kind)
            rows.forEachIndexed { i, row ->
                SummaryRow(row, i in charted) {
                    page.row = i
                    page.point = null
                }
            }
            if (rows.isNotEmpty()) ChartBox(page, charted.map { rows[it] })
        }
        Spacer(Modifier.navigationBarsPadding())
    }
}

/** The rows in the chart. Both values of the blood pressure belong together. */
private fun charted(page: StatsPage): List<Int> {
    val main = { row: Summary ->
        val subject = row.subject
        page.kind == Kind.PRESSURE && subject is Subject.OfField && subject.field.required
    }
    val chosen = page.row.coerceIn(0, maxOf(0, page.summaries.lastIndex))
    val row = page.summaries.getOrNull(chosen) ?: return emptyList()
    return if (main(row)) page.summaries.indices.filter { main(page.summaries[it]) }
    else listOf(chosen)
}

@Composable
private fun name(subject: Subject): String =
    when (subject) {
        is Subject.OfField -> stringResource(fieldRes(subject.field))
        is Subject.OfMeal -> stringResource(mealRes(subject.meal))
    }

@Composable
private fun Cells(name: String, values: List<String>, color: Color, weight: FontWeight? = null) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
        Text(
            name,
            Modifier.weight(1.4f),
            color = color,
            fontWeight = weight,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        for (value in values) {
            Text(value, Modifier.weight(1f), color = color, textAlign = TextAlign.End, maxLines = 1)
        }
    }
}

@Composable
private fun TableHeader(kind: Kind) {
    val name = if (kind == Kind.GLUCOSE) stringResource(R.string.field_glucose) else ""
    Box(Modifier.background(palette.bar).bottomLine(palette.border)) {
        Cells(
            name,
            listOf(
                    R.string.stats_min,
                    R.string.stats_latest,
                    R.string.stats_max,
                    R.string.stats_average,
                )
                .map { stringResource(it) },
            palette.mutedForeground,
        )
    }
}

@Composable
private fun SummaryRow(row: Summary, charted: Boolean, onClick: () -> Unit) {
    val decimals = Numbers.decimals(row.points.map { it.second })
    val value = { v: java.math.BigDecimal -> Numbers.fixed(v, decimals) }
    Box(
        Modifier.background(if (charted) palette.active else palette.background)
            .semantics { selected = charted }
            .clickable(onClick = onClick)
            .bottomLine(palette.border),
    ) {
        Cells(
            name(row.subject),
            listOf(value(row.min), value(row.latest), value(row.max), row.average.toPlainString()),
            palette.foreground,
        )
    }
}

/** A measured value and where it goes. */
private class Point(val time: Moment, val place: Place, val value: java.math.BigDecimal)

/** One line of the chart. */
private class Line(val name: String, val color: Color, val points: List<Point>)

@Composable
private fun ChartBox(page: StatsPage, rows: List<Summary>) {
    val colors = listOf(palette.link, palette.success)
    val lines = rows.mapIndexed { i, row ->
        // Dates that do not exist have no place.
        val points =
            row.points.mapNotNull { (time, value) ->
                time.minutes()?.let { Point(time, Place(it, Numbers.toReal(value)), value) }
            }
        Line(name(row.subject), colors[i % colors.size], points)
    }
    val title =
        if (page.kind == Kind.GLUCOSE) {
            "${stringResource(R.string.field_glucose)} (${lines.first().name})"
        } else {
            lines.joinToString(stringResource(R.string.stats_and)) { it.name }
        }
    Column(
        Modifier.fillMaxWidth().padding(16.dp, 14.dp, 16.dp, 20.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(title, fontWeight = FontWeight.Medium)
        Chart(page, lines)
        if (lines.size > 1) {
            Row(
                Modifier.padding(start = LEFT),
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                for (line in lines) {
                    Row {
                        Box(
                            Modifier.padding(top = 5.dp, end = 6.dp)
                                .size(10.dp)
                                .clip(RoundedCornerShape(2.dp))
                                .background(line.color),
                        )
                        Text(line.name, fontSize = 13.sp, color = palette.mutedForeground)
                    }
                }
            }
        }
        Text(
            stringResource(
                if (page.point == null) R.string.stats_chart_hint else R.string.stats_chart_other,
            ),
            fontSize = 13.sp,
            color = palette.mutedForeground,
        )
    }
}

private class Colors(val text: Color, val muted: Color, val border: Color, val back: Color)

@Composable
private fun Chart(page: StatsPage, lines: List<Line>) {
    val scale = Scale.of(lines.flatMap { line -> line.points.map { it.place } }) ?: return
    val measurer = rememberTextMeasurer()
    val res = LocalResources.current
    val colors =
        Colors(palette.foreground, palette.mutedForeground, palette.border, palette.background)
    val description = lines.joinToString(res.getString(R.string.stats_and)) { it.name }
    Canvas(
        Modifier.fillMaxWidth()
            .height(CHART_HEIGHT)
            .semantics { contentDescription = description }
            .pointerInput(lines) {
                detectTapGestures { offset ->
                    val left = (LEFT + INSET).toPx()
                    val width = size.width - left - INSET.toPx()
                    val across = (offset.x - left) / width
                    val all = lines.flatMap { it.points }
                    val i = scale.nearest(all.map { it.place }, across)
                    page.point = i?.let { all[it].time }
                }
            },
    ) {
        paint(scale, lines, page.point, colors, measurer)
    }
}

private fun DrawScope.paint(
    scale: Scale,
    lines: List<Line>,
    point: Moment?,
    colors: Colors,
    measurer: TextMeasurer,
) {
    val small = TextStyle(fontSize = 11.sp, color = colors.muted)
    val left = LEFT.toPx()
    val plotLeft = left + INSET.toPx()
    val plotRight = size.width - INSET.toPx()
    val plotTop = TOP.toPx()
    val plotBottom = size.height - BOTTOM.toPx()
    val x = { across: Float -> plotLeft + (plotRight - plotLeft) * across }
    val y = { value: Double -> plotTop + (plotBottom - plotTop) * scale.down(value) }
    for (mark in scale.marks) {
        val at = y(mark)
        drawLine(colors.border, Offset(left, at), Offset(size.width, at), 1.dp.toPx())
        val label = Numbers.fromReal(mark)?.let { Numbers.round(it).toPlainString() } ?: ""
        val text = measurer.measure(label, small)
        drawText(
            text,
            topLeft = Offset(left - 6.dp.toPx() - text.size.width, at - text.size.height / 2),
        )
    }
    for ((across, label) in scale.dates()) {
        val text = measurer.measure(label, small)
        val at = x(across) - text.size.width * across
        drawText(text, topLeft = Offset(at, plotBottom + 6.dp.toPx()))
    }
    for (line in lines) {
        val places =
            line.points.map { Offset(x(scale.across(it.place.minutes)), y(it.place.value)) }
        if (places.size > 1) {
            val path = Path()
            places.forEachIndexed { i, p ->
                if (i == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y)
            }
            drawPath(path, line.color, style = Stroke(2.dp.toPx()))
        }
        if (places.size <= MAX_DOTS) for (p in places) drawCircle(line.color, 3.dp.toPx(), p)
    }
    if (point != null) paintPoint(scale, lines, point, colors, measurer, x, y, plotTop, plotBottom)
}

/** Marks the tapped record and writes its values above the chart. */
private fun DrawScope.paintPoint(
    scale: Scale,
    lines: List<Line>,
    point: Moment,
    colors: Colors,
    measurer: TextMeasurer,
    x: (Float) -> Float,
    y: (Double) -> Float,
    top: Float,
    bottom: Float,
) {
    val values = ArrayList<String>()
    var across: Float? = null
    for (line in lines) {
        // All lines are about the same record.
        val found = line.points.firstOrNull { it.time == point } ?: continue
        across = scale.across(found.place.minutes)
        val at = Offset(x(across), y(found.place.value))
        values.add("${line.name} ${Numbers.plain(found.value)}")
        drawCircle(line.color, 5.dp.toPx(), at)
        drawCircle(colors.back, 2.5.dp.toPx(), at)
    }
    val place = across ?: return
    val px = x(place)
    drawLine(
        colors.muted,
        Offset(px, top - 4.dp.toPx()),
        Offset(px, bottom),
        1.dp.toPx(),
        pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f)),
    )
    val label = "${momentText(point)}  ${values.joinToString("  ")}"
    val text = measurer.measure(label, TextStyle(fontSize = 12.sp, color = colors.text))
    val pad = 6.dp.toPx()
    val boxWidth = text.size.width + 2 * pad
    val boxLeft = (px - boxWidth * place).coerceIn(0f, maxOf(0f, size.width - boxWidth))
    val boxTop = top - text.size.height - 10.dp.toPx()
    drawRoundRect(
        colors.back,
        Offset(boxLeft, boxTop),
        Size(boxWidth, text.size.height + 2 * 3.dp.toPx()),
        CornerRadius(4.dp.toPx()),
    )
    drawRoundRect(
        colors.border,
        Offset(boxLeft, boxTop),
        Size(boxWidth, text.size.height + 2 * 3.dp.toPx()),
        CornerRadius(4.dp.toPx()),
        style = Stroke(1.dp.toPx()),
    )
    drawText(text, topLeft = Offset(boxLeft + pad, boxTop + 3.dp.toPx()))
}
