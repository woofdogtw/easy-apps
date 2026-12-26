// The databases. Tap one to open it; long-press to pick several.
package tw.idv.woofdog.easyhealthrecord.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tw.idv.woofdog.easyhealthrecord.AppModel
import tw.idv.woofdog.easyhealthrecord.Bar
import tw.idv.woofdog.easyhealthrecord.DeleteFilesForm
import tw.idv.woofdog.easyhealthrecord.FileMode
import tw.idv.woofdog.easyhealthrecord.R
import tw.idv.woofdog.easyhealthrecord.Request
import tw.idv.woofdog.easyhealthrecord.Txt
import tw.idv.woofdog.easyhealthrecord.backup
import tw.idv.woofdog.easyhealthrecord.descript
import tw.idv.woofdog.easyhealthrecord.health.Access
import tw.idv.woofdog.easyhealthrecord.health.DbFile
import tw.idv.woofdog.easyhealthrecord.openFileForm
import tw.idv.woofdog.easyhealthrecord.tr
import tw.idv.woofdog.easyhealthrecord.txt

@Composable
fun FilesPane(model: AppModel) {
    val files = model.files
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            when {
                files == null ->
                    Busy(
                        tr(
                            R.string.files_loading,
                            "done" to model.filesDone,
                            "total" to model.filesTotal,
                        ),
                    )
                files.isEmpty() -> NoFiles(model)
                else ->
                    LazyColumn(Modifier.fillMaxSize()) {
                        items(files, key = { it.file.path }) { FileRow(model, it) }
                    }
            }
        }
        CommandBar(
            fileCommands(model),
            emptyList(),
            model.expanded == Bar.FILES,
            { model.expanded = if (it) Bar.FILES else null },
        )
    }
}

private fun fileCommands(model: AppModel): List<Cmd> {
    if (model.files == null) {
        val loading = txt(R.string.reason_loading)
        return listOf(
            Cmd(R.drawable.ic_plus, R.string.command_create_file, loading),
            Cmd(R.drawable.ic_archive_restore, R.string.command_restore, loading),
            Cmd(R.drawable.ic_list_checks, R.string.command_select_files, loading),
        )
    }
    val picked = model.picked
    if (picked != null) {
        val none = if (picked.isEmpty()) txt(R.string.reason_nothing_picked) else null
        val one: Txt? = if (picked.size == 1) null else none ?: txt(R.string.reason_one_file)
        val single = { model.pickedFiles().firstOrNull() }
        return listOf(
            Cmd(R.drawable.ic_trash, R.string.command_delete_files, none) {
                model.form = DeleteFilesForm(model.pickedFiles())
            },
            Cmd(R.drawable.ic_save, R.string.command_backup, none) { model.backup() },
            Cmd(R.drawable.ic_text_cursor_input, R.string.command_rename_file, one) {
                single()?.let { model.openFileForm(FileMode.Rename(it)) }
            },
            Cmd(
                R.drawable.ic_pencil,
                R.string.command_edit_descript,
                one
                    ?: single()
                        ?.takeIf { it.info.access != Access.READ_WRITE }
                        ?.let {
                            txt(R.string.reason_read_only)
                        },
            ) {
                single()?.let { model.openFileForm(FileMode.Descript(it)) }
            },
        )
    }
    val none = if (model.files.isNullOrEmpty()) txt(R.string.reason_no_files) else null
    return listOf(
        Cmd(R.drawable.ic_plus, R.string.command_create_file) {
            model.openFileForm(FileMode.Create)
        },
        Cmd(R.drawable.ic_archive_restore, R.string.command_restore) {
            model.request = Request.Restore
        },
        Cmd(R.drawable.ic_list_checks, R.string.command_select_files, none) {
            model.pickFiles(true)
        },
    )
}

@Composable
private fun NoFiles(model: AppModel) {
    Message(
        stringResource(R.string.files_empty_hint),
        Modifier.fillMaxSize(),
        icon = R.drawable.ic_heart_pulse,
        title = stringResource(R.string.files_empty),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button({ model.openFileForm(FileMode.Create) }, shape = RoundedCornerShape(8.dp)) {
                Text(stringResource(R.string.command_create_file))
            }
            OutlinedButton({ model.request = Request.Restore }, shape = RoundedCornerShape(8.dp)) {
                Text(stringResource(R.string.command_restore))
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun FileRow(model: AppModel, file: DbFile) {
    val res = LocalResources.current
    val haptic = LocalHapticFeedback.current
    val picked = model.picked?.contains(file.file)
    val open = LocalWide.current && model.book?.file?.file == file.file
    val access = file.info.access
    val (title, note) =
        if (access == Access.TOO_NEW) {
            file.name to stringResource(R.string.files_needs_update)
        } else {
            res.descript(file.info.descript) to file.name
        }
    Row(
        Modifier.fillMaxWidth()
            .background(if (picked ?: open) palette.active else palette.background)
            .combinedClickable(
                onLongClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    model.holdFile(file)
                },
                onClick = { model.tapFile(file) },
            )
            .bottomLine(palette.border)
            .padding(
                start = 16.dp,
                end = 16.dp,
                top = 10.dp,
                bottom = 10.dp,
            ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (picked != null) {
            Checkbox(picked, null)
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    title,
                    Modifier.weight(1f, fill = false),
                    fontSize = 16.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                when (access) {
                    Access.READ_ONLY ->
                        CompositionLocalProvider(
                            LocalContentColor provides palette.mutedForeground,
                        ) {
                            Ic(R.drawable.ic_lock, null, Modifier.padding(start = 6.dp).size(16.dp))
                        }
                    Access.TOO_NEW ->
                        CompositionLocalProvider(LocalContentColor provides palette.warning) {
                            Ic(
                                R.drawable.ic_triangle_alert,
                                null,
                                Modifier.padding(start = 6.dp).size(16.dp),
                            )
                        }
                    Access.READ_WRITE -> {}
                }
            }
            Text(
                note,
                fontSize = 13.sp,
                color = palette.mutedForeground,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
