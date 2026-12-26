// How the forms and questions look. What they do is in Forms.kt.
package tw.idv.woofdog.easycashaccount.ui

import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easycashaccount.AppModel
import tw.idv.woofdog.easycashaccount.DeleteFilesForm
import tw.idv.woofdog.easycashaccount.FileForm
import tw.idv.woofdog.easycashaccount.FileMode
import tw.idv.woofdog.easycashaccount.FindForm
import tw.idv.woofdog.easycashaccount.Form
import tw.idv.woofdog.easycashaccount.ImportForm
import tw.idv.woofdog.easycashaccount.ItemForm
import tw.idv.woofdog.easycashaccount.ItemMode
import tw.idv.woofdog.easycashaccount.KINDS
import tw.idv.woofdog.easycashaccount.LoginForm
import tw.idv.woofdog.easycashaccount.Notice
import tw.idv.woofdog.easycashaccount.OverwriteForm
import tw.idv.woofdog.easycashaccount.Part
import tw.idv.woofdog.easycashaccount.R
import tw.idv.woofdog.easycashaccount.RangeForm
import tw.idv.woofdog.easycashaccount.SyncForm
import tw.idv.woofdog.easycashaccount.TypeForm
import tw.idv.woofdog.easycashaccount.TypeMode
import tw.idv.woofdog.easycashaccount.Work
import tw.idv.woofdog.easycashaccount.amount
import tw.idv.woofdog.easycashaccount.close
import tw.idv.woofdog.easycashaccount.dateText
import tw.idv.woofdog.easycashaccount.dismiss
import tw.idv.woofdog.easycashaccount.firstOfMonth
import tw.idv.woofdog.easycashaccount.importName
import tw.idv.woofdog.easycashaccount.kindRes
import tw.idv.woofdog.easycashaccount.lastOfMonth
import tw.idv.woofdog.easycashaccount.ledger.Date
import tw.idv.woofdog.easycashaccount.ledger.Transaction
import tw.idv.woofdog.easycashaccount.monthBefore
import tw.idv.woofdog.easycashaccount.openType
import tw.idv.woofdog.easycashaccount.singleLine
import tw.idv.woofdog.easycashaccount.submit
import tw.idv.woofdog.easycashaccount.text
import tw.idv.woofdog.easycashaccount.tr

@Composable
fun FormView(model: AppModel, form: Form) {
    when (form) {
        is ItemForm -> Item(model, form)
        is FileForm -> FileView(model, form)
        is DeleteFilesForm -> DeleteFiles(model, form)
        is TypeForm -> TypeView(model, form)
        is FindForm -> Find(model, form)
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

// ---- Transactions ----

@Composable
private fun Item(model: AppModel, form: ItemForm) {
    val t = form.original
    when {
        form.mode == ItemMode.VIEW && t != null ->
            FormScreen(
                stringResource(R.string.item_view_title),
                { FormButton(stringResource(R.string.button_close)) { model.close(form) } },
            ) {
                Details(t)
                if (model.book?.locked() == null) Note(stringResource(R.string.item_view_hint))
            }
        form.mode == ItemMode.DELETE && t != null ->
            AlertBox(
                stringResource(R.string.item_delete_title),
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
                Details(t, short = true)
                ErrorText(stringResource(R.string.item_delete_warn))
                WorkStatus(form.work)
            }
        form.types.isEmpty() ->
            AlertBox(
                stringResource(R.string.item_create_title),
                { model.close(form) },
                {
                    CancelButton(model, form)
                    AlertButton(stringResource(R.string.book_add_types)) {
                        model.close(form)
                        model.openType(TypeMode.Create)
                    }
                },
            ) {
                Text(stringResource(R.string.item_no_types))
            }
        else -> ItemFields(model, form)
    }
}

@Composable
private fun Details(t: Transaction, short: Boolean = false) {
    val e = t.entry
    val none = stringResource(R.string.item_none)
    val plain =
        @Composable { text: String ->
            if (text.isBlank()) Text(none, color = palette.mutedForeground) else Text(text)
        }
    Column(verticalArrangement = Arrangement.spacedBy(if (short) 6.dp else 12.dp)) {
        if (!short) Detail(stringResource(R.string.column_no)) { Text(t.no.toString()) }
        Detail(stringResource(R.string.column_date)) { Text(dateText(e.date)) }
        Detail(stringResource(R.string.column_type)) { plain(e.typeName) }
        Detail(stringResource(R.string.column_kind)) {
            Text(stringResource(kindRes(e.kind)), color = kindColor(e.kind))
        }
        Detail(stringResource(R.string.column_money)) { MoneyText(e.money) }
        Detail(stringResource(R.string.column_descript)) {
            plain(if (short) singleLine(e.descript) else e.descript)
        }
        if (!short) Detail(stringResource(R.string.column_location)) { plain(e.location) }
    }
}

@Composable
private fun ItemFields(model: AppModel, form: ItemForm) {
    val busy = form.work.running
    val title =
        when (form.mode) {
            ItemMode.MODIFY -> R.string.item_modify_title
            else -> R.string.item_create_title
        }
    FormScreen(
        stringResource(title),
        {
            FormButton(stringResource(R.string.button_cancel), enabled = !form.work.stopping) {
                model.dismiss(form)
            }
            FormButton(
                stringResource(R.string.button_save),
                primary = true,
                enabled = !busy,
                busy = busy,
            ) {
                model.submit(form)
            }
        },
    ) {
        Field(
            stringResource(R.string.column_date),
            null,
        ) {
            DateField(form.date, { form.date = it }, enabled = !busy)
        }
        val noType = form.checked && form.typeIndex == null
        Field(
            stringResource(R.string.column_type),
            if (noType) stringResource(R.string.error_no_type) else null,
        ) {
            Choice(
                form.types.map(::singleLine),
                form.typeIndex,
                { form.typeIndex = it },
                enabled = !busy,
                hint = stringResource(R.string.item_choose_type),
                isError = noType,
            )
        }
        Field(stringResource(R.string.column_kind)) {
            Segments(
                KINDS.map { stringResource(kindRes(it)) },
                KINDS.indexOf(form.kind),
                { form.kind = KINDS[it] },
                enabled = !busy,
            )
        }
        val moneyError = form.moneyError()
        Field(stringResource(R.string.column_money), moneyError?.text()) {
            TextInput(
                form.money,
                { form.money = it },
                enabled = !busy,
                isError = moneyError != null,
                hint = "0",
                keyboard =
                    KeyboardOptions(
                        keyboardType = KeyboardType.Decimal,
                        imeAction = ImeAction.Next,
                    ),
            )
        }
        Field(stringResource(R.string.column_descript)) {
            TextInput(
                form.descript,
                { form.descript = it },
                enabled = !busy,
                keyboard = KeyboardOptions(imeAction = ImeAction.Next),
            )
        }
        Field(stringResource(R.string.column_location)) {
            TextInput(
                form.location,
                { form.location = it },
                enabled = !busy,
                keyboard = KeyboardOptions(imeAction = ImeAction.Done),
            )
        }
        if (form.isNew) {
            CheckRow(
                model.settings.keepAdding,
                { on -> model.updateSettings { it.copy(keepAdding = on) } },
                stringResource(R.string.item_keep_adding),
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

// ---- Types ----

@Composable
private fun TypeView(model: AppModel, form: TypeForm) {
    val mode = form.mode
    val busy = form.work.running
    val title =
        when {
            mode == TypeMode.Create -> R.string.type_create_title
            mode is TypeMode.Modify && form.merging -> R.string.type_merge_title
            mode is TypeMode.Modify -> R.string.type_modify_title
            else -> R.string.type_delete_title
        }
    AlertBox(
        stringResource(title),
        null,
        {
            if (mode is TypeMode.Modify && !form.merging) {
                AlertButton(
                    stringResource(R.string.button_delete),
                    danger = true,
                    enabled = !busy,
                ) {
                    model.close(form)
                    model.openType(TypeMode.Delete(mode.from))
                }
                Spacer(Modifier.weight(1f))
            }
            CancelButton(model, form)
            val (label, danger) =
                when {
                    mode is TypeMode.Delete -> R.string.button_delete to true
                    form.merging -> R.string.button_merge to true
                    else -> R.string.button_save to false
                }
            AlertButton(stringResource(label), danger, enabled = !busy && form.ready()) {
                model.submit(form)
            }
        },
    ) {
        val nameField =
            @Composable { error: String? ->
                Field(stringResource(R.string.type_name), error) {
                    TextInput(
                        form.name,
                        { form.name = it },
                        enabled = !busy,
                        isError = error != null,
                        hint = stringResource(R.string.type_name_hint),
                    )
                }
            }
        when {
            mode == TypeMode.Create -> {
                nameField(
                    if (form.exists && !busy) stringResource(R.string.error_type_exists) else null,
                )
                CheckRow(
                    model.settings.keepAddingTypes,
                    { on -> model.updateSettings { it.copy(keepAddingTypes = on) } },
                    stringResource(R.string.item_keep_adding),
                )
            }
            mode is TypeMode.Modify && form.merging ->
                ErrorText(
                    tr(
                        R.string.type_merge_warn,
                        "from" to singleLine(mode.from),
                        "to" to singleLine(form.value),
                        "count" to form.usage,
                    ),
                )
            mode is TypeMode.Modify -> {
                nameField(null)
                if (form.usage > 0) Note(tr(R.string.type_usage, "count" to form.usage))
            }
            mode is TypeMode.Delete -> {
                Note(tr(R.string.type_delete_warn, "name" to singleLine(mode.name)))
                if (form.usage > 0) ErrorText(tr(R.string.type_in_use, "count" to form.usage))
            }
        }
        WorkStatus(form.work)
    }
}

// ---- Search and display range ----

@Composable
private fun Find(model: AppModel, form: FindForm) {
    FormScreen(
        stringResource(R.string.find_title),
        {
            FormButton(stringResource(R.string.button_cancel)) { model.dismiss(form) }
            FormButton(stringResource(R.string.find_title), primary = true) { model.submit(form) }
        },
    ) {
        Column {
            RadioRow(!form.any, { form.any = false }, stringResource(R.string.find_all))
            RadioRow(form.any, { form.any = true }, stringResource(R.string.find_any))
        }
        for (part in Part.entries) FindPart(form, part)
        form.error?.let { ErrorText(it.text()) }
    }
}

@Composable
private fun FindPart(form: FindForm, part: Part) {
    val used = form.used[part.ordinal]
    val label =
        when (part) {
            Part.DATE -> R.string.column_date
            Part.TYPE -> R.string.column_type
            Part.KIND -> R.string.column_kind
            Part.MONEY -> R.string.column_money
            Part.DESCRIPT -> R.string.column_descript
            Part.LOCATION -> R.string.column_location
        }
    val text =
        @Composable {
            value: String,
            set: (String) -> Unit,
            keyboard: KeyboardOptions,
            modifier: Modifier ->
            TextInput(
                value,
                {
                    set(it)
                    form.typed(part, it)
                },
                modifier,
                keyboard = keyboard,
            )
        }
    val plain = KeyboardOptions(imeAction = ImeAction.Next)
    val number = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Next)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        CheckRow(used, { form.use(part, it) }, stringResource(label))
        val range =
            @Composable { from: @Composable (Modifier) -> Unit, to: @Composable (Modifier) -> Unit
                ->
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    from(Modifier.weight(1f))
                    Text("-")
                    to(Modifier.weight(1f))
                }
            }
        when (part) {
            Part.DATE ->
                range(
                    { DateField(form.from, { form.from = it }, it, enabled = used) },
                    { DateField(form.to, { form.to = it }, it, enabled = used) },
                )
            Part.TYPE -> text(form.typeName, { form.typeName = it }, plain, Modifier)
            Part.KIND ->
                Segments(
                    KINDS.map { stringResource(kindRes(it)) },
                    KINDS.indexOf(form.kind),
                    { form.kind = KINDS[it] },
                    enabled = used,
                )
            Part.MONEY ->
                range(
                    { text(form.moneyFrom, { v -> form.moneyFrom = v }, number, it) },
                    { text(form.moneyTo, { v -> form.moneyTo = v }, number, it) },
                )
            Part.DESCRIPT -> text(form.descript, { form.descript = it }, plain, Modifier)
            Part.LOCATION -> text(form.location, { form.location = it }, plain, Modifier)
        }
    }
}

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
        val last = monthBefore(today)
        val year = today.year * 10000
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((label, range) in
                listOf(
                    R.string.range_this_month to (firstOfMonth(today) to lastOfMonth(today)),
                    R.string.range_last_month to (last to lastOfMonth(last)),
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
                val (types, added) = plan.preview
                Text(tr(R.string.import_confirm, "from" to plan.from, "to" to form.to))
                Text(
                    tr(
                        R.string.import_preview,
                        "added" to amount(added.toBigDecimal()),
                        "types" to amount(types.toBigDecimal()),
                        "skipped" to amount((plan.transactions.size - added).toBigDecimal()),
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
