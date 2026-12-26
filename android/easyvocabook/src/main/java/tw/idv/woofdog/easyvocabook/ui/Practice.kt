// A question of the practice, and what was right after it. It follows
// rust/apps/easyvocabook/src/ui/practice.rs.
package tw.idv.woofdog.easyvocabook.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyvocabook.AppModel
import tw.idv.woofdog.easyvocabook.Book
import tw.idv.woofdog.easyvocabook.QuizPage
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.Stage
import tw.idv.woofdog.easyvocabook.Tab
import tw.idv.woofdog.easyvocabook.classText
import tw.idv.woofdog.easyvocabook.formName
import tw.idv.woofdog.easyvocabook.meanings
import tw.idv.woofdog.easyvocabook.openKinds
import tw.idv.woofdog.easyvocabook.openSync
import tw.idv.woofdog.easyvocabook.openView
import tw.idv.woofdog.easyvocabook.transitivityRes
import tw.idv.woofdog.easyvocabook.verbGroupRes
import tw.idv.woofdog.easyvocabook.vocab.Entry
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Outcome
import tw.idv.woofdog.easyvocabook.vocab.PAIR
import tw.idv.woofdog.easyvocabook.vocab.Question
import tw.idv.woofdog.easyvocabook.vocab.Reason
import tw.idv.woofdog.easyvocabook.vocab.TYPE
import tw.idv.woofdog.easyvocabook.vocab.Task
import tw.idv.woofdog.easyvocabook.vocab.Transitivity
import tw.idv.woofdog.easyvocabook.vocab.Verdict
import tw.idv.woofdog.easyvocabook.vocab.WORD
import tw.idv.woofdog.easyvocabook.vocab.Word

/** The widest the question gets, so that the eyes need not travel. */
private val WIDTH = 620.dp

@Composable
fun PracticePane(model: AppModel, book: Book, page: QuizPage) {
    val question = page.question
    val word = question?.let { book.word(it.id) }
    if (question == null || word == null) {
        return Nothing(model, book, page.words(book.words).isNotEmpty())
    }
    LaunchedEffect(page.asked) { page.scroll.scrollTo(0) }
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxWidth().verticalScroll(page.scroll)) {
            Column(
                Modifier.widthIn(max = WIDTH)
                    .fillMaxWidth()
                    .align(Alignment.TopCenter)
                    .padding(horizontal = 20.dp, vertical = 18.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                TaskLine(question, word, book.language)
                when (val task = question.task) {
                    is Task.Choose -> Choice(model, page, word, task.options, book.language)
                    else -> Writing(model, page, question, word, book)
                }
            }
        }
        Box(Modifier.fillMaxWidth().topLine(palette.border)) {
            Column(
                Modifier.widthIn(max = WIDTH)
                    .fillMaxWidth()
                    .align(Alignment.TopCenter)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Foot(model, page, book)
            }
        }
    }
}

/** The right or wrong mark. */
@Composable
private fun Mark(isRight: Boolean, size: Int = 20) {
    CompositionLocalProvider(
        LocalContentColor provides if (isRight) palette.success else palette.danger,
    ) {
        Ic(
            if (isRight) R.drawable.ic_circle_check else R.drawable.ic_circle_x,
            stringResource(if (isRight) R.string.quiz_right else R.string.quiz_wrong),
            Modifier.size(size.dp),
        )
    }
}

/** The class and what to do. */
@Composable
private fun TaskLine(question: Question, word: Word, language: Language) {
    val res = LocalResources.current
    val task =
        when (question.task) {
            Task.Pair ->
                if (word.entry.transitivity == Transitivity.TRANSITIVE) {
                    R.string.quiz_write_intransitive
                } else {
                    R.string.quiz_write_transitive
                }
            is Task.Write -> R.string.quiz_write
            is Task.Choose -> R.string.quiz_choose
        }
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Badge(res.classText(language, word.entry.cls))
        if (question.reason == Reason.NEW) {
            Text(
                stringResource(R.string.quiz_new_word),
                Modifier.background(palette.primary, RoundedCornerShape(4.dp))
                    .padding(horizontal = 5.dp),
                fontSize = 12.sp,
                color = palette.primaryForeground,
            )
        }
        Text(stringResource(task), color = palette.mutedForeground)
    }
}

/** A type of verb beside the question. */
@Composable
private fun Hint(t: Transitivity) {
    Text(
        stringResource(transitivityRes(t)),
        Modifier.border(1.dp, palette.inputBorder, RoundedCornerShape(4.dp))
            .padding(horizontal = 8.dp),
        fontSize = 14.sp,
        color = palette.mutedForeground,
    )
}

@Composable
private fun Writing(model: AppModel, page: QuizPage, question: Question, word: Word, book: Book) {
    val res = LocalResources.current
    val language = book.language
    val verdict = page.verdict
    // A synonym may have been written, which has other forms.
    val by = verdict?.let { book.word(it.answer) } ?: word
    val form = { label: String -> by.entry.form(label) }
    val first = remember(page.asked) { FocusRequester() }
    var asked = PAIR
    val task = question.task
    if (task is Task.Write) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Text(task.meaning, fontSize = 26.sp)
            task.hint?.let { Hint(it) }
        }
        val extra = task.extra
        asked = extra ?: ""
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            AnswerField(
                model,
                page,
                stringResource(R.string.field_word),
                page.word,
                { page.word = it },
                verdict?.outcome(WORD),
                by.entry.word to by.entry.reading,
                language,
                first,
                last = extra == null || extra == TYPE,
            )
            when (extra) {
                null -> {}
                TYPE -> TypeField(model, page, by.entry, verdict)
                else ->
                    AnswerField(
                        model,
                        page,
                        res.formName(extra),
                        page.form,
                        { page.form = it },
                        verdict?.outcome(extra),
                        (form(extra)?.value ?: "") to (form(extra)?.reading ?: ""),
                        language,
                        null,
                        last = true,
                        optional = extra == PAIR,
                    )
            }
        }
    } else {
        val e = word.entry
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
            e.transitivity?.let { Hint(it) }
        }
        Text(res.meanings(e.meanings), fontSize = 18.sp, color = palette.mutedForeground)
        val wanted = e.transitivity?.opposite
        AnswerField(
            model,
            page,
            wanted?.let { stringResource(transitivityRes(it)) } ?: "",
            page.form,
            { page.form = it },
            verdict?.outcome(PAIR),
            (form(PAIR)?.value ?: "") to (form(PAIR)?.reading ?: ""),
            language,
            first,
            last = true,
        )
    }
    if (verdict != null) {
        Rest(by.entry, asked, language)
        Synonyms(verdict, book)
    }
    // Not when the page opens, where the keyboard would hide everything else.
    LaunchedEffect(page.asked) {
        if (page.isAsking && page.count > 0) runCatching { first.requestFocus() }
    }
}

/** The label, the field, whether it is right, and the answer. */
@Composable
private fun AnswerField(
    model: AppModel,
    page: QuizPage,
    label: String,
    value: String,
    onChange: (String) -> Unit,
    outcome: Outcome?,
    answer: Pair<String, String>,
    language: Language,
    focus: FocusRequester?,
    last: Boolean,
    /** The word may not have it. */
    optional: Boolean = false,
) {
    val isRight = outcome == Outcome.RIGHT
    val focusManager = LocalFocusManager.current
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, fontSize = 13.sp, color = palette.mutedForeground)
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            TextInput(
                value,
                onChange,
                Modifier.weight(1f)
                    .then(if (focus != null) Modifier.focusRequester(focus) else Modifier),
                enabled = page.isAsking,
                isError = outcome != null && !isRight,
                hint =
                    stringResource(R.string.quiz_may_be_empty).takeIf { optional && page.isAsking },
                keyboard =
                    KeyboardOptions(imeAction = if (last) ImeAction.Done else ImeAction.Next),
                actions =
                    KeyboardActions(
                        onDone = {
                            if (!page.isBlank) {
                                // The fields are disabled next, so focus would move elsewhere.
                                focusManager.clearFocus()
                                model.answer(false)
                            }
                        },
                    ),
                native = language,
            )
            if (outcome != null) Mark(isRight)
        }
        if (outcome != null) {
            val (text, reading) = answer
            Box(Modifier.padding(start = 4.dp)) {
                if (text.isEmpty() && reading.isEmpty()) {
                    Text(stringResource(R.string.quiz_nothing))
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        NativeText(
                            text.ifEmpty { reading },
                            language,
                            color = if (isRight) palette.foreground else palette.danger,
                        )
                        if (text.isNotEmpty() && reading.isNotEmpty() && reading != text) {
                            NativeText(
                                reading,
                                language,
                                fontSize = 13.sp,
                                color = palette.mutedForeground,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun TypeField(model: AppModel, page: QuizPage, answer: Entry, verdict: Verdict?) {
    val outcome = verdict?.outcome(TYPE)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(
            stringResource(R.string.field_transitivity),
            fontSize = 13.sp,
            color = palette.mutedForeground,
        )
        Segments(
            Transitivity.entries.map { stringResource(transitivityRes(it)) },
            Transitivity.entries.indexOf(page.transitivity),
            { model.setType(Transitivity.entries[it]) },
            enabled = page.isAsking,
        )
        if (outcome != null) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Mark(outcome == Outcome.RIGHT)
                answer.transitivity?.let { Text(stringResource(transitivityRes(it))) }
            }
        }
    }
}

/** What has not been asked, to learn it on the way. */
@Composable
private fun Rest(e: Entry, asked: String, language: Language) {
    val res = LocalResources.current
    val forms = language.forms(e.cls).filter { it != asked }.mapNotNull { e.form(it) }
    val type = e.transitivity?.takeIf { asked != TYPE }
    if (forms.isEmpty() && type == null && e.group == null) return
    Column(
        Modifier.fillMaxWidth().topLine(palette.border).padding(top = 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (f in forms) Line(res.formName(f.label)) { Both(f.value, f.reading, language) }
        type?.let {
            Line(stringResource(R.string.field_transitivity)) {
                Text(stringResource(transitivityRes(it)))
            }
        }
        e.group?.let {
            Line(stringResource(R.string.field_verb_group)) {
                Text(stringResource(verbGroupRes(it)))
            }
        }
    }
}

@Composable
private fun Synonyms(verdict: Verdict, book: Book) {
    val words = verdict.synonyms.mapNotNull { book.word(it) }
    if (words.isEmpty()) return
    FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(stringResource(R.string.quiz_synonyms), color = palette.mutedForeground)
        for (w in words) Both(w.entry.word, w.entry.reading, book.language)
    }
}

@Composable
private fun Choice(
    model: AppModel,
    page: QuizPage,
    word: Word,
    options: List<String>,
    language: Language,
) {
    val e = word.entry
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
    val answered = page.isAnswered
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        options.forEachIndexed { i, option ->
            val chosen = i in page.chosen
            val isRight = option in e.meanings
            val color =
                when {
                    answered && isRight -> palette.success
                    answered && chosen -> palette.danger
                    else -> palette.border
                }
            val shape = RoundedCornerShape(8.dp)
            Row(
                Modifier.fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .border(1.dp, color, shape)
                    .then(
                        if (page.isAsking) Modifier.clickable { model.chooseOption(i) }
                        else Modifier,
                    )
                    .padding(end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // The row handles the tap; the box only shows the state.
                Checkbox(chosen, null, Modifier.padding(horizontal = 12.dp))
                Text(option, Modifier.weight(1f).padding(vertical = 10.dp), fontSize = 16.sp)
                if (answered && (isRight || chosen)) Mark(isRight)
            }
        }
    }
}

@Composable
private fun Foot(model: AppModel, page: QuizPage, book: Book) {
    val shape = RoundedCornerShape(8.dp)
    val verdict = page.verdict
    val focusManager = LocalFocusManager.current
    if (verdict == null) {
        val saving = page.stage == Stage.Saving
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(
                {
                    focusManager.clearFocus()
                    model.answer(true)
                },
                Modifier.weight(1f).height(46.dp),
                enabled = !saving,
                shape = shape,
            ) {
                Text(stringResource(R.string.quiz_give_up))
            }
            Button(
                {
                    focusManager.clearFocus()
                    model.answer(false)
                },
                Modifier.weight(1f).height(46.dp),
                enabled = !saving && !page.isBlank,
                shape = shape,
            ) {
                Text(stringResource(R.string.quiz_submit))
            }
        }
        return
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Mark(verdict.isRight, 24)
        Text(summary(verdict, book), Modifier.weight(1f), fontWeight = FontWeight.Medium)
    }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        OutlinedButton(
            { page.question?.id?.let { model.openView(it, listOf(it)) } },
            Modifier.weight(1f).height(46.dp),
            shape = shape,
        ) {
            Text(stringResource(R.string.command_view))
        }
        Button({ model.nextQuestion() }, Modifier.weight(1f).height(46.dp), shape = shape) {
            Text(stringResource(R.string.quiz_next))
        }
    }
}

@Composable
private fun summary(verdict: Verdict, book: Book): String {
    val res = LocalResources.current
    val partly = verdict.isPartlyRight
    if (verdict.isRight) return stringResource(R.string.quiz_right)
    if (verdict.hasGivenUp) return stringResource(R.string.quiz_gave_up)
    val other = verdict.other?.let { book.word(it) }
    if (other != null) {
        // In the middle of a sentence.
        val kind =
            (other.entry.transitivity?.let { res.getString(transitivityRes(it)) }
                    ?: res.getString(R.string.quiz_another_word))
                .lowercase()
        return tw.idv.woofdog.easyvocabook.tr(
            if (partly) R.string.quiz_partly_other else R.string.quiz_wrong_other,
            "word" to other.entry.word,
            "kind" to kind,
        )
    }
    return stringResource(if (partly) R.string.quiz_partly else R.string.quiz_wrong)
}

/** No question: there are no words, or none of them can be asked in the wanted ways. */
@Composable
private fun Nothing(model: AppModel, book: Book, hasWords: Boolean) {
    val shape = RoundedCornerShape(8.dp)
    if (hasWords) {
        Message(
            stringResource(R.string.quiz_no_question_text),
            Modifier.fillMaxSize(),
            icon = R.drawable.ic_graduation_cap,
            title = stringResource(R.string.quiz_no_question),
        ) {
            Button({ model.openKinds() }, shape = shape) {
                Text(stringResource(R.string.command_kinds))
            }
        }
        return
    }
    Message(
        stringResource(
            if (book.untouched) R.string.quiz_empty_text else R.string.quiz_empty_text_changed,
        ),
        Modifier.fillMaxSize(),
        icon = R.drawable.ic_graduation_cap,
        title = stringResource(R.string.quiz_empty),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button({ model.showTab(Tab.WORDS) }, shape = shape) {
                Text(stringResource(R.string.quiz_to_words))
            }
            if (book.untouched) {
                OutlinedButton({ model.openSync() }, shape = shape) {
                    Text(stringResource(R.string.book_sync))
                }
            }
        }
    }
}
