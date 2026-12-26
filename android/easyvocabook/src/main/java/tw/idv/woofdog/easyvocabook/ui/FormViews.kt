// How the forms and questions look. What they do is in Forms.kt.
package tw.idv.woofdog.easyvocabook.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyvocabook.AppModel
import tw.idv.woofdog.easyvocabook.CONDITIONS
import tw.idv.woofdog.easyvocabook.ClearPracticeForm
import tw.idv.woofdog.easyvocabook.DeleteFilesForm
import tw.idv.woofdog.easyvocabook.DeleteWordForm
import tw.idv.woofdog.easyvocabook.FileForm
import tw.idv.woofdog.easyvocabook.FileMode
import tw.idv.woofdog.easyvocabook.Form
import tw.idv.woofdog.easyvocabook.FormFields
import tw.idv.woofdog.easyvocabook.ImportForm
import tw.idv.woofdog.easyvocabook.KindsForm
import tw.idv.woofdog.easyvocabook.LoginForm
import tw.idv.woofdog.easyvocabook.Notice
import tw.idv.woofdog.easyvocabook.Option
import tw.idv.woofdog.easyvocabook.OverwriteForm
import tw.idv.woofdog.easyvocabook.Part
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.SearchForm
import tw.idv.woofdog.easyvocabook.SentenceFields
import tw.idv.woofdog.easyvocabook.SyncForm
import tw.idv.woofdog.easyvocabook.ViewForm
import tw.idv.woofdog.easyvocabook.WordForm
import tw.idv.woofdog.easyvocabook.WordMode
import tw.idv.woofdog.easyvocabook.Work
import tw.idv.woofdog.easyvocabook.classText
import tw.idv.woofdog.easyvocabook.close
import tw.idv.woofdog.easyvocabook.dismiss
import tw.idv.woofdog.easyvocabook.formName
import tw.idv.woofdog.easyvocabook.importCounts
import tw.idv.woofdog.easyvocabook.importName
import tw.idv.woofdog.easyvocabook.languageRes
import tw.idv.woofdog.easyvocabook.meanings
import tw.idv.woofdog.easyvocabook.modifyDuplicate
import tw.idv.woofdog.easyvocabook.modifyViewed
import tw.idv.woofdog.easyvocabook.readingRes
import tw.idv.woofdog.easyvocabook.submit
import tw.idv.woofdog.easyvocabook.text
import tw.idv.woofdog.easyvocabook.tr
import tw.idv.woofdog.easyvocabook.transitivityRes
import tw.idv.woofdog.easyvocabook.turn
import tw.idv.woofdog.easyvocabook.verbGroupRes
import tw.idv.woofdog.easyvocabook.viewTag
import tw.idv.woofdog.easyvocabook.vocab.Condition
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.QuizKind
import tw.idv.woofdog.easyvocabook.vocab.Transitivity
import tw.idv.woofdog.easyvocabook.vocab.VerbGroup
import tw.idv.woofdog.easyvocabook.vocab.suggestTags

@Composable
fun FormView(model: AppModel, form: Form) {
    when (form) {
        is WordForm -> WordView(model, form)
        is ViewForm -> CardView(model, form)
        is DeleteWordForm -> DeleteWord(model, form)
        is ClearPracticeForm -> ClearPractice(model, form)
        is KindsForm -> KindsView(model, form)
        is SearchForm -> SearchView(model, form)
        is FileForm -> FileView(model, form)
        is DeleteFilesForm -> DeleteFiles(model, form)
        is ImportForm -> Import(model, form)
        is OverwriteForm -> Overwrite(model, form)
        is Notice -> NoticeView(model, form)
        is SyncForm -> SyncView(model, form)
        is LoginForm -> LoginView(model, form)
    }
}

/** Progress of long work, and the error of the last attempt. */
@Composable
private fun WorkStatus(work: Work) {
    if (work.running && work.total > 0) {
        LinearProgressIndicator(
            { work.done.toFloat() / work.total },
            Modifier.fillMaxWidth().height(4.dp),
        )
        Note(tr(R.string.work_progress, "done" to work.done, "total" to work.total))
    }
    work.error?.let { ErrorText(it.text()) }
}

@Composable
private fun CancelButton(model: AppModel, form: Form, label: Int = R.string.button_cancel) {
    AlertButton(stringResource(label), enabled = !form.work.stopping) { model.dismiss(form) }
}

// ---- Words ----

@Composable
private fun WordView(model: AppModel, form: WordForm) {
    val res = LocalResources.current
    val busy = form.work.running
    val entry = form.entry(res)
    val duplicate = model.book?.let { form.duplicate(it.words, entry) }
    val language = form.language
    LaunchedEffect(form.filled) { form.scroll.scrollTo(0) }
    val info = duplicate?.let {
        var about = res.meanings(it.entry.meanings)
        if (it.entry.tags.isNotEmpty()) {
            about += res.getString(R.string.word_separator) + res.meanings(it.entry.tags)
        }
        tr(R.string.word_duplicate, "word" to it.entry.word, "about" to about) to true
    }
    FormScreen(
        stringResource(
            if (form.mode == WordMode.MODIFY) R.string.word_modify_title
            else R.string.word_create_title,
        ),
        {
            FormButton(stringResource(R.string.button_cancel), enabled = !form.work.stopping) {
                model.dismiss(form)
            }
            FormButton(
                stringResource(R.string.button_save),
                primary = true,
                enabled = !busy && form.ready(entry),
                busy = busy,
            ) {
                model.submit(form, res)
            }
        },
        info = info,
        scroll = form.scroll,
        extra =
            if (form.mode == WordMode.CREATE) {
                {
                    CheckRow(
                        form.keepAdding,
                        { form.keepAdding = it },
                        stringResource(R.string.word_keep_adding),
                        enabled = !busy,
                    )
                }
            } else null,
    ) {
        val required = stringResource(R.string.word_required)
        Field(
            stringResource(R.string.field_word),
            required.takeIf { form.wordTouched && entry.word.isEmpty() },
        ) {
            TextInput(
                form.word,
                {
                    form.word = it
                    form.wordTouched = true
                },
                enabled = !busy,
                isError = form.wordTouched && entry.word.isEmpty(),
                keyboard = next,
                native = language,
            )
        }
        Field(stringResource(readingRes(language))) {
            TextInput(
                form.reading,
                { form.reading = it },
                enabled = !busy,
                keyboard = next,
                native = language,
            )
        }
        Field(stringResource(R.string.field_class)) {
            val classes = form.classes
            Choice(
                classes.map {
                    if (it.isEmpty()) res.getString(R.string.word_no_class)
                    else res.classText(language, it)
                },
                classes.indexOf(form.cls).takeIf { it >= 0 },
                {
                    form.cls = classes[it]
                    form.suggested = null
                },
                enabled = !busy,
            )
        }
        if (form.hasTypes) {
            Field(stringResource(R.string.field_transitivity)) {
                Segments(
                    Transitivity.entries.map { stringResource(transitivityRes(it)) },
                    Transitivity.entries.indexOf(form.transitivity),
                    { form.transitivity = Transitivity.entries[it] },
                    enabled = !busy,
                )
            }
            Field(stringResource(R.string.field_verb_group)) {
                Segments(
                    VerbGroup.entries.map { stringResource(verbGroupRes(it)) },
                    VerbGroup.entries.indexOf(form.group),
                    {
                        form.group = VerbGroup.entries[it]
                        form.suggested = null
                    },
                    enabled = !busy,
                )
            }
        }
        Field(
            "${stringResource(R.string.field_meaning)}  ${stringResource(R.string.word_meanings_note)}",
            required.takeIf { form.meaningsTouched && entry.meanings.isEmpty() },
        ) {
            TextInput(
                form.meanings,
                {
                    form.meanings = it
                    form.meaningsTouched = true
                },
                Modifier.heightIn(min = 96.dp),
                enabled = !busy,
                isError = form.meaningsTouched && entry.meanings.isEmpty(),
                lines = 3,
            )
        }
        if (duplicate != null && form.mode != WordMode.MODIFY) {
            OutlinedButton(
                { model.modifyDuplicate(form, res) },
                enabled = !busy,
                shape = RoundedCornerShape(8.dp),
            ) {
                Text(stringResource(R.string.word_modify_duplicate))
            }
        }
        Tags(model, form)
        Field(stringResource(R.string.field_note)) {
            TextInput(form.note, { form.note = it }, enabled = !busy, keyboard = next)
        }
        Forms(form)
        Sentences(form)
        WorkStatus(form.work)
    }
}

private val next = KeyboardOptions(imeAction = ImeAction.Next)

@Composable
private fun Tags(model: AppModel, form: WordForm) {
    val busy = form.work.running
    val words = model.book?.words.orEmpty()
    val suggested = suggestTags(words, form.tags, form.tag)
    Field(stringResource(R.string.field_tags)) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (form.tags.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    for (tag in form.tags.toList()) {
                        Row(
                            Modifier.heightIn(min = 32.dp)
                                .background(
                                    palette.muted,
                                    RoundedCornerShape(50),
                                )
                                .padding(start = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(tag, fontSize = 14.sp)
                            IconButton(
                                { form.tags.remove(tag) },
                                Modifier.size(32.dp),
                                enabled = !busy,
                            ) {
                                Ic(
                                    R.drawable.ic_x,
                                    tr(R.string.word_remove_tag, "tag" to tag),
                                    Modifier.size(14.dp),
                                )
                            }
                        }
                    }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextInput(
                    form.tag,
                    { form.tag = it },
                    Modifier.weight(1f),
                    enabled = !busy,
                    hint = stringResource(R.string.word_tag_hint).takeIf { form.tags.isEmpty() },
                    keyboard = KeyboardOptions(imeAction = ImeAction.Done),
                    actions = KeyboardActions(onDone = { form.addTag() }),
                )
                TextButton({ form.addTag() }, enabled = !busy && form.tag.isNotBlank()) {
                    Text(stringResource(R.string.input_add_tag))
                }
            }
            if (suggested.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    for (tag in suggested) TagChip("+ $tag") { if (!busy) form.putTag(tag) }
                }
            }
        }
    }
}

/** A title with the buttons that belong to it. */
@Composable
private fun Section(title: String, buttons: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(title, Modifier.weight(1f), fontWeight = FontWeight.SemiBold)
        buttons()
    }
}

@Composable
private fun SmallButton(icon: Int, label: String, enabled: Boolean, onClick: () -> Unit) {
    TextButton(onClick, enabled = enabled) {
        Ic(icon, null, Modifier.size(16.dp))
        Spacer(Modifier.width(6.dp))
        Text(label)
    }
}

@Composable
private fun RemoveButton(enabled: Boolean, onClick: () -> Unit) {
    IconButton(onClick, Modifier.size(40.dp), enabled = enabled) {
        Ic(R.drawable.ic_x, stringResource(R.string.word_remove), Modifier.size(18.dp))
    }
}

@Composable
private fun Forms(form: WordForm) {
    val res = LocalResources.current
    val busy = form.work.running
    val readings = form.language == Language.JAPANESE
    Section(stringResource(R.string.field_forms)) {
        if (form.canSuggest) {
            SmallButton(R.drawable.ic_wand_sparkles, stringResource(R.string.word_suggest), !busy) {
                form.suggest(res)
            }
        }
        SmallButton(R.drawable.ic_plus, stringResource(R.string.word_add_form), !busy) {
            form.more.add(FormFields("", "", "", ""))
        }
    }
    val own = form.ownForms()
    if (own.isEmpty() && form.more.isEmpty()) {
        Note(stringResource(R.string.word_no_forms))
    } else if (readings) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Spacer(Modifier.width(labelWidth()))
            Box(Modifier.weight(1f)) { Note(stringResource(R.string.word_written)) }
            Box(Modifier.weight(1f)) { Note(stringResource(R.string.field_reading)) }
        }
    }
    for (f in own) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(res.formName(f.label), Modifier.width(labelWidth()), fontSize = 14.sp)
            TextInput(
                f.value,
                { f.value = it },
                Modifier.weight(1f),
                !busy,
                keyboard = next,
                native = form.language,
            )
            if (readings) {
                TextInput(
                    f.reading,
                    { f.reading = it },
                    Modifier.weight(1f),
                    !busy,
                    keyboard = next,
                    native = form.language,
                )
            }
        }
    }
    for (f in form.more.toList()) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextInput(
                f.name,
                { f.name = it },
                Modifier.width(labelWidth()),
                !busy,
                hint = stringResource(R.string.word_form_name),
                keyboard = next,
            )
            TextInput(
                f.value,
                { f.value = it },
                Modifier.weight(1f),
                !busy,
                keyboard = next,
                native = form.language,
            )
            if (readings) {
                TextInput(
                    f.reading,
                    { f.reading = it },
                    Modifier.weight(1f),
                    !busy,
                    keyboard = next,
                    native = form.language,
                )
            }
            RemoveButton(!busy) { form.more.remove(f) }
        }
    }
    if (form.lacksName) ErrorText(stringResource(R.string.word_name_missing))
    form.suggested?.let { Note(it.text()) }
}

@Composable
private fun Sentences(form: WordForm) {
    val busy = form.work.running
    Section(stringResource(R.string.field_sentences)) {
        SmallButton(R.drawable.ic_plus, stringResource(R.string.word_sentence), !busy) {
            form.sentences.add(SentenceFields("", ""))
        }
    }
    if (form.sentences.isEmpty()) Note(stringResource(R.string.word_no_sentences))
    for (s in form.sentences.toList()) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                TextInput(
                    s.text,
                    { s.text = it },
                    enabled = !busy,
                    hint = stringResource(R.string.word_sentence),
                    keyboard = next,
                    native = form.language,
                )
                TextInput(
                    s.translation,
                    { s.translation = it },
                    enabled = !busy,
                    hint = stringResource(R.string.word_translation),
                    keyboard = next,
                )
            }
            RemoveButton(!busy) { form.sentences.remove(s) }
        }
    }
}

// ---- Seeing and deleting a word ----

@Composable
private fun CardView(model: AppModel, form: ViewForm) {
    val res = LocalResources.current
    val book = model.book
    val word = book?.word(form.id)
    LaunchedEffect(form.id) { form.scroll.scrollTo(0) }
    FormScreen(
        stringResource(R.string.card_title),
        {
            IconButton({ model.turn(form, false) }, enabled = form.beside(false) != null) {
                Ic(R.drawable.ic_chevron_left, stringResource(R.string.card_previous))
            }
            IconButton({ model.turn(form, true) }, enabled = form.beside(true) != null) {
                Ic(R.drawable.ic_chevron_right, stringResource(R.string.card_next))
            }
            FormButton(
                stringResource(R.string.command_modify),
                enabled = word != null && book.locked() == null,
            ) {
                model.modifyViewed(form, res)
            }
            FormButton(stringResource(R.string.button_close), primary = true) { model.close(form) }
        },
        scroll = form.scroll,
    ) {
        if (book != null && word != null) {
            Card(
                word,
                book.words,
                book.language,
                if (form.hasLinks) { tag -> model.viewTag(form, tag) } else null,
            )
        }
    }
}

@Composable
private fun DeleteWord(model: AppModel, form: DeleteWordForm) {
    val res = LocalResources.current
    val e = form.word.entry
    val language = model.book?.language ?: Language.OTHER
    AlertBox(
        stringResource(R.string.word_delete_title),
        null,
        {
            CancelButton(model, form)
            AlertButton(
                stringResource(R.string.button_delete),
                danger = true,
                enabled = !form.work.running,
            ) {
                model.submit(form)
            }
        },
    ) {
        Both(e.word, e.reading, language)
        Text(res.meanings(e.meanings))
        ErrorText(stringResource(R.string.word_delete_warn))
        WorkStatus(form.work)
    }
}

@Composable
private fun ClearPractice(model: AppModel, form: ClearPracticeForm) {
    AlertBox(
        stringResource(R.string.clear_title),
        null,
        {
            CancelButton(model, form)
            AlertButton(
                stringResource(R.string.button_clear),
                danger = true,
                enabled = !form.work.running,
            ) {
                model.submit(form)
            }
        },
    ) {
        ErrorText(stringResource(R.string.clear_warn))
        Text(stringResource(R.string.clear_text))
        WorkStatus(form.work)
    }
}

// ---- The kinds of questions ----

fun kindRes(kind: QuizKind): Int =
    when (kind) {
        QuizKind.WRITE -> R.string.kinds_write
        QuizKind.CHOOSE -> R.string.kinds_choose
        QuizKind.PAIR -> R.string.kinds_pair
    }

@Composable
private fun KindsView(model: AppModel, form: KindsForm) {
    AlertBox(
        stringResource(R.string.kinds_title),
        { model.dismiss(form) },
        {
            CancelButton(model, form)
            AlertButton(stringResource(R.string.button_ok), enabled = form.ready()) {
                model.submit(form)
            }
        },
    ) {
        Note(stringResource(R.string.kinds_label))
        Column {
            for (kind in form.choices) {
                CheckRow(
                    form.kinds.has(kind),
                    { form.set(kind, it) },
                    stringResource(kindRes(kind)),
                )
            }
        }
    }
}

// ---- Searching ----

private fun partRes(part: Part): Int =
    when (part) {
        Part.WORD -> R.string.search_word
        Part.CONTENT -> R.string.search_content
        Part.CLASS -> R.string.search_class
        Part.TAG -> R.string.search_tag
        Part.CONDITION -> R.string.search_condition
        Part.CREATED -> R.string.search_created
    }

private fun conditionRes(condition: Condition): Int =
    when (condition) {
        Condition.NEW -> R.string.search_new
        Condition.WEAK -> R.string.search_weak
        Condition.DUE -> R.string.search_due
    }

@Composable
private fun SearchView(model: AppModel, form: SearchForm) {
    val res = LocalResources.current
    val reversed = Part.CREATED in form.used && form.range == null
    FormScreen(
        stringResource(R.string.search_title),
        {
            FormButton(stringResource(R.string.button_cancel)) { model.dismiss(form) }
            FormButton(
                stringResource(R.string.search_button),
                primary = true,
                enabled = form.search() != null,
            ) {
                model.submit(form)
            }
        },
        info = if (reversed) stringResource(R.string.search_reversed) to true else null,
        scroll = form.scroll,
    ) {
        Segments(
            listOf(stringResource(R.string.search_all), stringResource(R.string.search_any)),
            if (form.any) 1 else 0,
            { form.any = it == 1 },
        )
        for (part in Part.entries) {
            if (part == Part.CLASS && form.classes.isEmpty()) continue
            if (part == Part.TAG && form.tags.isEmpty()) continue
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                CheckRow(part in form.used, { form.use(part, it) }, stringResource(partRes(part)))
                Box(Modifier.padding(start = 36.dp)) { SearchPart(form, part, res) }
            }
        }
    }
}

@Composable
private fun SearchPart(form: SearchForm, part: Part, res: android.content.res.Resources) {
    val options =
        @Composable { list: List<Option>, name: (String) -> String ->
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                for (o in list) {
                    CheckRow(
                        o.on,
                        {
                            o.on = it
                            form.use(part)
                        },
                        name(o.key),
                    )
                }
            }
        }
    when (part) {
        Part.WORD ->
            TextInput(
                form.word,
                {
                    form.word = it
                    form.use(part)
                },
                keyboard = next,
                native = form.language,
            )
        Part.CONTENT ->
            TextInput(
                form.content,
                {
                    form.content = it
                    form.use(part)
                },
                keyboard = next,
            )
        Part.CLASS ->
            options(form.classes) {
                if (it.isEmpty()) res.getString(R.string.word_no_class)
                else res.classText(form.language, it)
            }
        Part.TAG -> options(form.tags) { it }
        Part.CONDITION ->
            Choice(
                CONDITIONS.map { stringResource(conditionRes(it)) },
                form.condition,
                {
                    form.condition = it
                    form.use(part)
                },
            )
        Part.CREATED ->
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DateField(
                    form.from,
                    {
                        form.from = it
                        form.use(part)
                    },
                    Modifier.weight(1f),
                )
                Text("\u2013")
                DateField(
                    form.to,
                    {
                        form.to = it
                        form.use(part)
                    },
                    Modifier.weight(1f),
                )
            }
    }
}

// ---- Files ----

@Composable
private fun FileView(model: AppModel, form: FileForm) {
    val title =
        when (form.mode) {
            FileMode.Create -> R.string.file_create_title
            is FileMode.Rename -> R.string.file_rename_title
            is FileMode.Descript -> R.string.file_descript_title
            is FileMode.SaveAs -> R.string.file_save_as_title
        }
    val busy = form.work.running
    AlertBox(
        stringResource(title),
        null,
        {
            CancelButton(model, form)
            AlertButton(
                stringResource(
                    if (form.mode == FileMode.Create) R.string.command_create_file
                    else R.string.button_ok,
                ),
                enabled = !busy && form.ready(),
            ) {
                model.submit(form)
            }
        },
    ) {
        if (form.mode !is FileMode.Descript) {
            Field(stringResource(R.string.file_name), form.nameError()?.text()) {
                TextInput(
                    form.name,
                    { form.name = it },
                    enabled = !busy,
                    isError = form.nameError() != null,
                    hint = stringResource(R.string.file_name_hint),
                )
            }
        }
        if (form.mode !is FileMode.Rename) {
            Field(stringResource(R.string.file_descript)) {
                TextInput(
                    form.descript,
                    { form.descript = it },
                    enabled = !busy,
                    hint = stringResource(R.string.file_descript_hint),
                )
            }
        }
        if (form.mode == FileMode.Create) {
            Field(stringResource(R.string.file_language)) {
                Choice(
                    Language.entries.map { stringResource(languageRes(it)) },
                    Language.entries.indexOf(form.language),
                    { form.language = Language.entries[it] },
                    enabled = !busy,
                )
            }
            Note(stringResource(R.string.file_language_note))
        }
        WorkStatus(form.work)
    }
}

@Composable
private fun Names(names: List<String>) {
    val shown =
        if (names.size <= 10) names
        else names.take(9) + tr(R.string.file_more, "count" to names.size - 9)
    Note(shown.joinToString("\n"))
}

@Composable
private fun DeleteFiles(model: AppModel, form: DeleteFilesForm) {
    AlertBox(
        stringResource(R.string.file_delete_title),
        null,
        {
            CancelButton(model, form)
            AlertButton(
                stringResource(R.string.button_delete),
                danger = true,
                enabled = !form.work.running,
            ) {
                model.submit(form)
            }
        },
    ) {
        ErrorText(stringResource(R.string.file_delete_warn))
        Names(form.files.map { it.name })
        WorkStatus(form.work)
    }
}

@Composable
private fun Overwrite(model: AppModel, form: OverwriteForm) {
    AlertBox(
        stringResource(R.string.file_overwrite_title),
        null,
        {
            CancelButton(model, form)
            AlertButton(stringResource(R.string.button_overwrite), danger = true) {
                model.close(form)
                form.confirm()
            }
        },
    ) {
        ErrorText(stringResource(R.string.file_overwrite_warn))
        Names(form.names)
    }
}

// ---- Import ----

@Composable
private fun Import(model: AppModel, form: ImportForm) {
    val res = LocalResources.current
    val plan = form.plan
    val busy = form.work.running
    AlertBox(
        stringResource(R.string.import_title),
        null,
        {
            CancelButton(
                model,
                form,
                if (form.sources.isEmpty()) R.string.button_close else R.string.button_cancel,
            )
            if (form.sources.isNotEmpty()) {
                AlertButton(
                    stringResource(R.string.command_import),
                    enabled = !busy && form.ready(),
                ) {
                    model.submit(form, res)
                }
            }
        },
    ) {
        when {
            form.sources.isEmpty() -> Note(stringResource(R.string.import_no_files))
            plan != null && plan.isEmpty ->
                ErrorText(tr(R.string.import_nothing, "from" to plan.from))
            plan != null -> {
                Text(tr(R.string.import_confirm, "from" to plan.from, "to" to form.to))
                Text(importCounts(res, plan.preview))
                Note(stringResource(R.string.import_no_undo))
            }
            else -> {
                Field(stringResource(R.string.import_choose)) {
                    Choice(
                        form.sources.map { importName(res, it) },
                        form.source,
                        { form.source = it },
                        enabled = !busy,
                    )
                }
                CheckRow(
                    form.withLog,
                    { form.withLog = it },
                    stringResource(R.string.import_with_log),
                    enabled = !busy,
                )
                val sources =
                    if (form.language == Language.OTHER) stringResource(R.string.import_note_other)
                    else
                        tr(
                            R.string.import_note,
                            "language" to stringResource(languageRes(form.language)),
                        )
                Note(sources + stringResource(R.string.import_note_same))
            }
        }
        WorkStatus(form.work)
    }
}

// ---- Questions ----

@Composable
private fun NoticeView(model: AppModel, form: Notice) {
    AlertBox(
        form.title.text(),
        { model.close(form) },
        {
            AlertButton(
                stringResource(
                    if (form.choices.isEmpty()) R.string.button_ok else R.string.button_cancel,
                ),
            ) {
                model.close(form)
            }
            for (choice in form.choices) {
                AlertButton(choice.label.text(), choice.danger) {
                    model.close(form)
                    choice.run()
                }
            }
        },
    ) {
        Text(form.text.text())
    }
}
