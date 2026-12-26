// How the forms and questions look. What they do is in Forms.kt.
package tw.idv.woofdog.easyhealthrecord.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyhealthrecord.AppModel
import tw.idv.woofdog.easyhealthrecord.DeleteFilesForm
import tw.idv.woofdog.easyhealthrecord.FileForm
import tw.idv.woofdog.easyhealthrecord.FileMode
import tw.idv.woofdog.easyhealthrecord.Form
import tw.idv.woofdog.easyhealthrecord.ImportForm
import tw.idv.woofdog.easyhealthrecord.LoginForm
import tw.idv.woofdog.easyhealthrecord.Notice
import tw.idv.woofdog.easyhealthrecord.OverwriteForm
import tw.idv.woofdog.easyhealthrecord.R
import tw.idv.woofdog.easyhealthrecord.RangeForm
import tw.idv.woofdog.easyhealthrecord.RecordForm
import tw.idv.woofdog.easyhealthrecord.RecordMode
import tw.idv.woofdog.easyhealthrecord.SyncForm
import tw.idv.woofdog.easyhealthrecord.Work
import tw.idv.woofdog.easyhealthrecord.close
import tw.idv.woofdog.easyhealthrecord.count
import tw.idv.woofdog.easyhealthrecord.daysUntil
import tw.idv.woofdog.easyhealthrecord.dismiss
import tw.idv.woofdog.easyhealthrecord.fieldRes
import tw.idv.woofdog.easyhealthrecord.firstOfMonth
import tw.idv.woofdog.easyhealthrecord.health.Date
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.Meal
import tw.idv.woofdog.easyhealthrecord.health.Numbers
import tw.idv.woofdog.easyhealthrecord.health.Record
import tw.idv.woofdog.easyhealthrecord.importName
import tw.idv.woofdog.easyhealthrecord.kindRes
import tw.idv.woofdog.easyhealthrecord.lastOfMonth
import tw.idv.woofdog.easyhealthrecord.mealRes
import tw.idv.woofdog.easyhealthrecord.momentText
import tw.idv.woofdog.easyhealthrecord.singleLine
import tw.idv.woofdog.easyhealthrecord.submit
import tw.idv.woofdog.easyhealthrecord.text
import tw.idv.woofdog.easyhealthrecord.tr
import tw.idv.woofdog.easyhealthrecord.unitRes

@Composable
fun FormView(model: AppModel, form: Form) {
    when (form) {
        is RecordForm -> RecordView(model, form)
        is FileForm -> FileView(model, form)
        is DeleteFilesForm -> DeleteFiles(model, form)
        is RangeForm -> Range(model, form)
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

// ---- Records ----

@Composable
private fun title(form: RecordForm): String {
    val action =
        when (form.mode) {
            RecordMode.CREATE,
            RecordMode.CREATE_AS -> R.string.record_create_title
            RecordMode.MODIFY -> R.string.record_modify_title
            RecordMode.DELETE -> R.string.record_delete_title
            RecordMode.VIEW -> R.string.record_view_title
        }
    return "${stringResource(action)} - ${stringResource(kindRes(form.kind))}"
}

@Composable
private fun RecordView(model: AppModel, form: RecordForm) {
    val res = LocalResources.current
    val r = form.original
    when {
        form.mode == RecordMode.VIEW && r != null ->
            FormScreen(
                title(form),
                { FormButton(stringResource(R.string.button_close)) { model.close(form) } },
            ) {
                Details(form.kind, r)
                val missing =
                    form.kind.fields.filterIndexed { i, _ ->
                        (r.entry.values.getOrNull(i)?.signum() ?: 0) == 0
                    }
                if (missing.isNotEmpty()) {
                    Note(
                        tr(
                            R.string.record_not_measured,
                            "names" to
                                missing.joinToString(stringResource(R.string.record_separator)) {
                                    res.getString(fieldRes(it))
                                },
                        ),
                    )
                }
                if (model.book?.locked() == null) Note(stringResource(R.string.record_view_hint))
            }
        form.mode == RecordMode.DELETE && r != null ->
            AlertBox(
                title(form),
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
                Details(form.kind, r, short = true)
                ErrorText(stringResource(R.string.record_delete_warn))
                WorkStatus(form.work)
            }
        else -> RecordFields(model, form)
    }
}

/** Only what has been measured. */
@Composable
private fun Details(kind: Kind, r: Record, short: Boolean = false) {
    val e = r.entry
    Column(verticalArrangement = Arrangement.spacedBy(if (short) 6.dp else 12.dp)) {
        Detail(stringResource(R.string.field_time)) { Text(momentText(e.time)) }
        kind.fields.forEachIndexed { i, field ->
            val value = e.values.getOrNull(i) ?: return@forEachIndexed
            if (value.signum() == 0) return@forEachIndexed
            Detail(stringResource(fieldRes(field))) {
                val unit = unitRes(field)?.takeIf { !short }?.let { stringResource(it) }
                Text(
                    buildAnnotatedString {
                        append(Numbers.plain(value))
                        if (unit != null) {
                            withStyle(
                                SpanStyle(color = palette.mutedForeground, fontSize = 13.sp),
                            ) {
                                append("  $unit")
                            }
                        }
                    },
                )
            }
        }
        if (kind == Kind.GLUCOSE) {
            Detail(stringResource(R.string.field_meal)) { Text(stringResource(mealRes(e.meal))) }
        }
        val comment = if (short) singleLine(e.comment) else e.comment.trim()
        if (!short || comment.isNotEmpty()) {
            Detail(stringResource(R.string.field_comment)) {
                if (comment.isEmpty()) {
                    Text(stringResource(R.string.record_none), color = palette.mutedForeground)
                } else {
                    Text(comment)
                }
            }
        }
        if (!short) Detail(stringResource(R.string.field_id)) { Text(r.id.toString()) }
    }
}

@Composable
private fun RecordFields(model: AppModel, form: RecordForm) {
    val busy = form.work.running
    val res = LocalResources.current
    val hint = form.hint()
    val ready = form.entry() != null
    FormScreen(
        title(form),
        {
            FormButton(stringResource(R.string.button_cancel), enabled = !form.work.stopping) {
                model.dismiss(form)
            }
            FormButton(
                stringResource(R.string.button_save),
                primary = true,
                enabled = !busy && ready,
                busy = busy,
            ) {
                model.submit(form)
            }
        },
        info = hint?.let { (text, warn) -> text.text() to warn },
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.weight(1f)) {
                Field(stringResource(R.string.record_date)) {
                    DateField(form.date, { form.date = it }, enabled = !busy)
                }
            }
            Box(Modifier.weight(1f)) {
                Field(stringResource(R.string.record_time)) {
                    TimeField(
                        form.hour,
                        form.minute,
                        { h, m ->
                            form.hour = h
                            form.minute = m
                        },
                        enabled = !busy,
                    )
                }
            }
        }
        val fields = form.kind.fields
        val last = fields.lastIndex
        val value =
            @Composable { i: Int, modifier: Modifier ->
                val field = fields[i]
                val error = form.valueError(i)
                val latest = form.latest.getOrNull(i)?.let { Numbers.plain(it) }
                Box(modifier) {
                    Field(res.getString(fieldRes(field)), error?.text()) {
                        TextInput(
                            form.values[i],
                            { form.values[i] = it },
                            enabled = !busy,
                            isError = error != null,
                            hint = latest?.let { tr(R.string.record_last, "value" to it) },
                            keyboard =
                                KeyboardOptions(
                                    keyboardType =
                                        if (field.integer) KeyboardType.Number
                                        else KeyboardType.Decimal,
                                    imeAction = ImeAction.Next,
                                ),
                        )
                        if (error == null) unitRes(field)?.let { Note(stringResource(it)) }
                    }
                }
            }
        if (form.kind == Kind.WEIGHT) {
            // There are too many for one column.
            for (pair in fields.indices.chunked(2)) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    for (i in pair) value(i, Modifier.weight(1f))
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        } else {
            for (i in 0..last) value(i, Modifier.fillMaxWidth())
        }
        if (form.kind == Kind.GLUCOSE) {
            Field(stringResource(R.string.field_meal)) {
                Segments(
                    Meal.entries.map { stringResource(mealRes(it)) },
                    Meal.entries.indexOf(form.meal),
                    { form.meal = Meal.entries[it] },
                    enabled = !busy,
                )
            }
        }
        Field(stringResource(R.string.field_comment)) {
            TextInput(
                form.comment,
                { form.comment = it },
                enabled = !busy,
                keyboard = KeyboardOptions(imeAction = ImeAction.Done),
            )
        }
        WorkStatus(form.work)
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

// ---- Display range ----

@Composable
private fun Range(model: AppModel, form: RangeForm) {
    val reversed = form.from > form.to
    AlertBox(
        stringResource(R.string.range_title),
        { model.dismiss(form) },
        {
            if (model.book?.list?.content?.range != null) {
                AlertButton(stringResource(R.string.button_clear)) {
                    model.close(form)
                    model.setRange(null)
                }
                Spacer(Modifier.weight(1f))
            }
            CancelButton(model, form)
            AlertButton(stringResource(R.string.button_ok), enabled = !reversed) {
                model.submit(form)
            }
        },
    ) {
        val today = Date.today()
        val year = today.year * 10000
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((label, range) in
                listOf(
                    R.string.range_last_30 to (daysUntil(today, 30) to today),
                    R.string.range_last_90 to (daysUntil(today, 90) to today),
                    R.string.range_this_month to (firstOfMonth(today) to lastOfMonth(today)),
                    R.string.range_this_year to (Date(year + 101) to Date(year + 1231)),
                )) {
                OutlinedButton(
                    {
                        form.from = range.first
                        form.to = range.second
                    },
                    shape = RoundedCornerShape(8.dp),
                    contentPadding =
                        androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp),
                ) {
                    Text(stringResource(label), fontSize = 13.sp)
                }
            }
        }
        Field(stringResource(R.string.stats_from)) { DateField(form.from, { form.from = it }) }
        Field(stringResource(R.string.stats_to)) { DateField(form.to, { form.to = it }) }
        if (reversed) ErrorText(stringResource(R.string.range_reversed))
        Note(stringResource(R.string.range_note))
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
                val preview = plan.preview
                Text(tr(R.string.import_confirm, "from" to plan.from, "to" to form.to))
                Text(
                    tr(
                        R.string.import_preview,
                        "added" to count(preview.total),
                        "weight" to count(preview.weight),
                        "pressure" to count(preview.pressure),
                        "glucose" to count(preview.glucose),
                        "skipped" to count(plan.records.count - preview.total),
                    ),
                )
                Note(stringResource(R.string.import_no_undo))
            }
            else ->
                Field(stringResource(R.string.import_choose)) {
                    Choice(
                        form.sources.map { importName(res, it) },
                        form.source,
                        { form.source = it },
                        enabled = !busy,
                    )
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
