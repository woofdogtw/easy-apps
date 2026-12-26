// Everything about one word, for looking it up and before deleting it. It follows
// rust/apps/easyvocabook/src/ui/card.rs.
package tw.idv.woofdog.easyvocabook.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.classOf
import tw.idv.woofdog.easyvocabook.count
import tw.idv.woofdog.easyvocabook.dateText
import tw.idv.woofdog.easyvocabook.formName
import tw.idv.woofdog.easyvocabook.meanings
import tw.idv.woofdog.easyvocabook.percent
import tw.idv.woofdog.easyvocabook.tr
import tw.idv.woofdog.easyvocabook.verbGroupRes
import tw.idv.woofdog.easyvocabook.vocab.Date
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Word
import tw.idv.woofdog.easyvocabook.vocab.nextIn
import tw.idv.woofdog.easyvocabook.vocab.questions
import tw.idv.woofdog.easyvocabook.vocab.skill

/** Kanji are drawn the Japanese way in a Japanese book. */
fun TextStyle.native(language: Language): TextStyle =
    when (language) {
        Language.JAPANESE -> copy(localeList = LocaleList("ja"))
        Language.ENGLISH -> copy(localeList = LocaleList("en"))
        Language.OTHER -> this
    }

/** A text in the language of the book. */
@Composable
fun NativeText(
    text: String,
    language: Language,
    modifier: Modifier = Modifier,
    fontSize: androidx.compose.ui.unit.TextUnit = androidx.compose.ui.unit.TextUnit.Unspecified,
    color: androidx.compose.ui.graphics.Color = androidx.compose.ui.graphics.Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    fontWeight: androidx.compose.ui.text.font.FontWeight? = null,
) {
    Text(
        text,
        modifier,
        color = color,
        fontSize = fontSize,
        fontWeight = fontWeight,
        maxLines = maxLines,
        overflow = if (maxLines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
        style = LocalTextStyle.current.native(language),
    )
}

/** A short text with a border. */
@Composable
fun Badge(text: String) {
    // A word without a class has nothing to show.
    if (text.isEmpty()) return
    Text(
        text,
        Modifier.border(1.dp, palette.inputBorder, RoundedCornerShape(4.dp))
            .padding(horizontal = 5.dp),
        fontSize = 12.sp,
        color = palette.mutedForeground,
        maxLines = 1,
    )
}

/** A tag; it lists the words with the same tag when [onClick] is given. */
@Composable
fun TagChip(text: String, onClick: (() -> Unit)? = null) {
    val shape = RoundedCornerShape(50)
    Text(
        text,
        Modifier.border(1.dp, palette.inputBorder, shape)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = if (onClick != null) 12.dp else 9.dp, vertical = 3.dp),
        fontSize = 13.sp,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

/** The writing with the reading behind it. */
@Composable
fun Both(value: String, reading: String, language: Language) {
    val (main, more) = if (value.isEmpty()) reading to "" else value to reading
    Row(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        NativeText(main, language)
        if (more.isNotEmpty() && more != main) {
            NativeText(more, language, fontSize = 13.sp, color = palette.mutedForeground)
        }
    }
}

/** The width of the names on the left. The English ones are longer. */
@Composable
fun labelWidth(): Dp =
    if (LocalResources.current.configuration.locales[0].language == "zh") 80.dp else 104.dp

/** A line with a name on the left. */
@Composable
fun Line(name: String, content: @Composable () -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(name, Modifier.width(labelWidth()), color = palette.mutedForeground)
        Box(Modifier.weight(1f)) { content() }
    }
}

/** [others] are the words to look for homophones in. */
@Composable
fun Card(word: Word, others: List<Word>, language: Language, onTag: ((String) -> Unit)? = null) {
    val res = LocalResources.current
    val e = word.entry
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            itemVerticalAlignment = Alignment.Bottom,
        ) {
            NativeText(e.word, language, fontSize = 30.sp)
            if (e.reading.isNotEmpty()) {
                NativeText(
                    e.reading,
                    language,
                    Modifier.padding(bottom = 4.dp),
                    fontSize = 18.sp,
                    color = palette.mutedForeground,
                )
            }
        }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Badge(res.classOf(word, language))
            e.group?.let { Badge(stringResource(verbGroupRes(it))) }
            for (tag in e.tags) TagChip(tag, onTag?.let { { it(tag) } })
        }
        Column {
            val numbered = e.meanings.size > 1
            e.meanings.forEachIndexed { i, meaning ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (numbered) Text("${i + 1}.", fontSize = 18.sp)
                    Text(meaning, Modifier.weight(1f), fontSize = 18.sp)
                }
            }
        }
        if (e.forms.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                for (f in e.forms) Line(res.formName(f.label)) {
                    Both(f.value, f.reading, language)
                }
            }
        }
        for (s in e.sentences) {
            Row(Modifier.height(IntrinsicSize.Min)) {
                Box(Modifier.width(3.dp).fillMaxHeight().background(palette.border))
                Column(Modifier.padding(start = 10.dp)) {
                    NativeText(s.text, language)
                    if (s.translation.isNotEmpty()) {
                        Text(s.translation, color = palette.mutedForeground)
                    }
                }
            }
        }
        if (e.note.isNotEmpty()) {
            Row(
                Modifier.fillMaxWidth()
                    .background(palette.muted, RoundedCornerShape(8.dp))
                    .padding(8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Ic(R.drawable.ic_info, null, Modifier.padding(top = 2.dp).size(16.dp))
                Text(e.note, Modifier.weight(1f))
            }
        }
        Relatives(word, others, language)
        Text(practiceInfo(word), color = palette.mutedForeground, fontSize = 14.sp)
    }
}

/** Other words with the same spelling, and those that only sound the same. */
@Composable
private fun Relatives(word: Word, others: List<Word>, language: Language) {
    val res = LocalResources.current
    val e = word.entry
    val spelling = e.word.lowercase()
    val rest = others.filter { it.id != word.id }
    val isSame = { w: Word -> w.entry.word.lowercase() == spelling }
    val same = rest.filter(isSame)
    val homophones = rest.filter {
        e.reading.isNotEmpty() && it.entry.reading == e.reading && !isSame(it)
    }
    if (same.isEmpty() && homophones.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (same.isNotEmpty()) {
            Line(stringResource(R.string.card_same_word)) {
                Column {
                    for (w in same) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Badge(res.classOf(w, language))
                            Text(res.meanings(w.entry.meanings))
                        }
                    }
                }
            }
        }
        if (homophones.isNotEmpty()) {
            Line(stringResource(R.string.card_homophones)) {
                Column {
                    for (w in homophones) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            NativeText(w.entry.word, language)
                            Text(res.meanings(w.entry.meanings))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun practiceInfo(word: Word): String {
    val created = tr(R.string.card_created, "date" to dateText(word.created.date))
    val last = word.log.lastOrNull() ?: return tr(R.string.card_new, "created" to created)
    val days = nextIn(word.log, Date.today()) ?: 0
    val due =
        when {
            days <= 0 -> stringResource(R.string.card_due_today)
            days == 1L -> stringResource(R.string.card_due_tomorrow)
            else -> tr(R.string.card_due_in, "days" to days)
        }
    return tr(
        R.string.card_practiced,
        "count" to count(questions(word)),
        "skill" to percent(skill(word.log)),
        "date" to dateText(last.time.date),
        "due" to due,
        "created" to created,
    )
}
