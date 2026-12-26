// The parts that every screen is made of. They follow the desktop version and the WinRT one:
// a command bar at the bottom, Pivot tabs, and forms with their buttons at the bottom.
package tw.idv.woofdog.easyvocabook.ui

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenu
import androidx.compose.material3.ExposedDropdownMenuAnchorType
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.colorResource
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import tw.idv.woofdog.easyvocabook.R
import tw.idv.woofdog.easyvocabook.Txt
import tw.idv.woofdog.easyvocabook.dateText
import tw.idv.woofdog.easyvocabook.vocab.Date
import tw.idv.woofdog.easyvocabook.vocab.Language

/** Shows a short message at the bottom, such as why a command cannot be used. */
val LocalSay = staticCompositionLocalOf<(Txt) -> Unit> { {} }

/**
 * The space is wide enough for more than one column: the window for panes and forms, and inside a
 * book its own pane, for tables.
 */
val LocalWide = staticCompositionLocalOf { false }

@Composable
fun Ic(@DrawableRes id: Int, label: String? = null, modifier: Modifier = Modifier.size(20.dp)) {
    Icon(painterResource(id), label, modifier, LocalContentColor.current)
}

/** The picture of the program like the desktop version: the launcher icon as a square. */
@Composable
fun Logo(size: Dp) {
    Box(
        Modifier.size(size)
            .clipToBounds()
            .background(colorResource(R.color.ic_launcher_background)),
        contentAlignment = Alignment.Center,
    ) {
        // The layer is 108dp, of which launchers show the middle 72dp.
        Image(
            painterResource(R.mipmap.ic_launcher_foreground),
            null,
            Modifier.requiredSize(size * 1.5f),
        )
    }
}

/** A line between areas. */
fun Modifier.topLine(color: Color) = drawBehind {
    drawLine(color, Offset(0f, 0f), Offset(size.width, 0f), 1.dp.toPx())
}

fun Modifier.bottomLine(color: Color) = drawBehind {
    drawLine(color, Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx())
}

@Composable
fun IconAction(@DrawableRes icon: Int, @StringRes label: Int, onClick: () -> Unit) {
    IconButton(onClick = onClick, Modifier.size(48.dp)) { Ic(icon, stringResource(label)) }
}

@Composable
fun TopBar(title: String, navigation: @Composable RowScope.() -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .background(palette.bar)
            .bottomLine(palette.border)
            .statusBarsPadding()
            .height(56.dp)
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        navigation()
        Text(
            title,
            Modifier.weight(1f).padding(start = 8.dp, end = 8.dp),
            fontSize = 20.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** A command of a command bar. A reason means that it cannot be used now. */
class Cmd(
    @param:DrawableRes val icon: Int,
    @param:StringRes val label: Int,
    val reason: Txt? = null,
    /** Commands that open from this one, such as the kinds of statistics. */
    val menu: List<Cmd> = emptyList(),
    val run: () -> Unit = {},
)

/**
 * Icons, and with "…" their labels and the other commands, like the CommandBar of WinRT and the
 * desktop version. A command that cannot be used is faded; tapping it tells why.
 */
@Composable
fun CommandBar(
    main: List<Cmd>,
    more: List<Cmd>,
    expanded: Boolean,
    onExpand: (Boolean) -> Unit,
    lead: String? = null,
) {
    val say = LocalSay.current
    val run = { cmd: Cmd ->
        onExpand(false)
        val reason = cmd.reason
        if (reason != null) say(reason) else cmd.run()
    }
    Row(
        Modifier.fillMaxWidth()
            .background(palette.bar)
            .topLine(palette.border)
            .navigationBarsPadding()
            .heightIn(min = 56.dp)
            .padding(horizontal = 2.dp),
    ) {
        if (lead != null) {
            Text(
                lead,
                Modifier.weight(1f).align(Alignment.CenterVertically).padding(start = 10.dp),
                fontSize = 12.sp,
                color = palette.mutedForeground,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        } else {
            Spacer(Modifier.weight(1f))
        }
        for (cmd in main) {
            if (cmd.menu.isEmpty()) {
                CommandButton(cmd.icon, cmd.label, cmd.reason != null, expanded) { run(cmd) }
                continue
            }
            Box {
                var open by remember { mutableStateOf(false) }
                CommandButton(cmd.icon, cmd.label, cmd.reason != null, expanded) {
                    if (cmd.reason != null) run(cmd) else open = true
                }
                CommandMenu(cmd.menu, open, { open = false }) {
                    open = false
                    run(it)
                }
            }
        }
        Box {
            // A command of "…" with a menu, such as sorting, shows it in the place of the others.
            var sub by remember { mutableStateOf<Cmd?>(null) }
            CommandButton(R.drawable.ic_ellipsis, R.string.app_more, false, expanded) {
                sub = null
                onExpand(!expanded)
            }
            CommandMenu(
                sub?.menu ?: more,
                expanded && more.isNotEmpty(),
                {
                    sub = null
                    onExpand(false)
                },
            ) {
                if (it.menu.isNotEmpty() && it.reason == null) {
                    sub = it
                } else {
                    sub = null
                    run(it)
                }
            }
        }
    }
}

@Composable
private fun CommandMenu(items: List<Cmd>, open: Boolean, onClose: () -> Unit, run: (Cmd) -> Unit) {
    DropdownMenu(open, onDismissRequest = onClose, border = BorderStroke(1.dp, palette.border)) {
        for (cmd in items) {
            DropdownMenuItem(
                text = { Text(stringResource(cmd.label)) },
                onClick = { run(cmd) },
                modifier = Modifier.alpha(if (cmd.reason != null) 0.36f else 1f),
                // 0 leaves the place of the icon empty, such as for an option that is not chosen.
                leadingIcon = { if (cmd.icon != 0) Ic(cmd.icon) else Spacer(Modifier.size(20.dp)) },
            )
        }
    }
}

@Composable
private fun CommandButton(
    @DrawableRes icon: Int,
    @StringRes label: Int,
    off: Boolean,
    expanded: Boolean,
    onClick: () -> Unit,
) {
    val text = stringResource(label)
    Column(
        Modifier.width(60.dp)
            .heightIn(min = 56.dp)
            .clip(RoundedCornerShape(6.dp))
            .clickable(onClickLabel = text, role = Role.Button, onClick = onClick)
            .alpha(if (off) 0.36f else 1f)
            .padding(top = 16.dp, bottom = if (expanded) 8.dp else 0.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Ic(icon, text)
        if (expanded) {
            Text(
                text,
                Modifier.padding(top = 4.dp, start = 2.dp, end = 2.dp),
                fontSize = 11.sp,
                lineHeight = 13.sp,
                textAlign = TextAlign.Center,
                maxLines = 2,
            )
        }
    }
}

/** The tabs of WinRT: large titles in a row, which scrolls if the language makes them long. */
@Composable
fun Pivot(
    titles: List<String>,
    selected: Int,
    onSelect: (Int) -> Unit,
    small: Boolean = false,
    @DrawableRes icons: List<Int> = emptyList(),
) {
    Row(
        Modifier.fillMaxWidth()
            .bottomLine(palette.border)
            .horizontalScroll(rememberScrollState())
            .padding(start = 16.dp, end = 16.dp, top = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(22.dp),
    ) {
        titles.forEachIndexed { i, title ->
            val on = i == selected
            val line = palette.foreground
            val color = if (on) palette.foreground else palette.mutedForeground
            Row(
                Modifier.selectable(on, role = Role.Tab) { onSelect(i) }
                    .drawBehind {
                        if (on) {
                            val y = size.height - 1.dp.toPx()
                            drawLine(line, Offset(0f, y), Offset(size.width, y), 2.dp.toPx())
                        }
                    }
                    .padding(top = 2.dp, bottom = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                icons.getOrNull(i)?.let {
                    CompositionLocalProvider(LocalContentColor provides color) { Ic(it) }
                }
                Text(title, fontSize = if (small) 16.sp else 20.sp, color = color, maxLines = 1)
            }
        }
    }
}

/** A strip above a list, such as the display range. */
@Composable
fun Strip(@DrawableRes icon: Int, text: String, action: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth()
            .background(palette.muted)
            .bottomLine(palette.border)
            .heightIn(min = 44.dp)
            .padding(start = 16.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Ic(icon)
        Text(text, Modifier.weight(1f), fontSize = 13.sp)
        action()
    }
}

/** A message in the middle of an empty area. */
@Composable
fun Message(
    text: String,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    title: String? = null,
    iconColor: Color = palette.mutedForeground,
    buttons: @Composable ColumnScope.() -> Unit = {},
) {
    Column(
        modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(28.dp, 40.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (icon != null) {
            CompositionLocalProvider(LocalContentColor provides iconColor) {
                Ic(icon, null, Modifier.size(40.dp))
            }
        }
        if (title != null) Text(title, fontSize = 17.sp, textAlign = TextAlign.Center)
        Text(text, color = palette.mutedForeground, textAlign = TextAlign.Center)
        buttons()
    }
}

@Composable
fun Scrim(onClick: (() -> Unit)?, content: @Composable BoxScope.() -> Unit) {
    Box(
        Modifier.fillMaxSize()
            .background(Color(if (palette.isDark) 0xAA000000 else 0x40000000))
            .clickable(remember { MutableInteractionSource() }, null) { onClick?.invoke() },
    ) {
        content()
    }
}

/**
 * A form or the details of something: the whole screen on a phone, a card on a tablet. The buttons
 * are at the bottom, above the keyboard.
 */
@Composable
fun FormScreen(
    title: String,
    footer: @Composable RowScope.() -> Unit,
    /** A line above the buttons that stays in sight, and whether it is a warning. */
    info: Pair<String, Boolean>? = null,
    /** For a form that scrolls by itself, such as when it is filled again. */
    scroll: ScrollState? = null,
    /** Above the buttons, such as a check box that belongs to them. */
    extra: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val wide = LocalWide.current
    val scrolled = scroll ?: rememberScrollState()
    val body: @Composable (Modifier, Boolean) -> Unit = { modifier, fill ->
        Column(modifier.background(palette.background)) {
            Row(
                Modifier.fillMaxWidth()
                    .background(palette.bar)
                    .bottomLine(palette.border)
                    .then(if (fill) Modifier.statusBarsPadding() else Modifier)
                    .height(56.dp)
                    .padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(title, fontSize = 20.sp, fontWeight = FontWeight.Medium, maxLines = 1)
            }
            Column(
                Modifier.weight(1f, fill = fill).verticalScroll(scrolled).padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                content = content,
            )
            if (info != null) {
                Text(
                    info.first,
                    Modifier.fillMaxWidth()
                        .topLine(palette.border)
                        .padding(start = 18.dp, end = 18.dp, top = 9.dp),
                    fontSize = 13.sp,
                    color = if (info.second) palette.danger else palette.mutedForeground,
                )
            }
            if (extra != null) {
                Box(
                    Modifier.fillMaxWidth()
                        .then(if (info == null) Modifier.topLine(palette.border) else Modifier)
                        .padding(start = 10.dp, end = 16.dp, top = 2.dp),
                ) {
                    extra()
                }
            }
            Row(
                Modifier.fillMaxWidth()
                    .then(
                        if (info == null && extra == null) Modifier.topLine(palette.border)
                        else Modifier,
                    )
                    .then(if (fill) Modifier.navigationBarsPadding() else Modifier)
                    .padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                content = footer,
            )
        }
    }
    if (!wide) {
        // The empty pointerInput keeps touches from reaching the list beneath.
        Box(
            Modifier.fillMaxSize()
                .background(palette.background)
                .pointerInput(Unit) {}
                .imePadding(),
        ) {
            body(Modifier.fillMaxSize(), true)
        }
        return
    }
    Scrim(null) {
        BoxWithConstraints(Modifier.fillMaxSize().imePadding(), Alignment.Center) {
            body(
                Modifier.width(520.dp)
                    .heightIn(max = maxHeight * 0.92f)
                    .clip(RoundedCornerShape(14.dp))
                    .border(1.dp, palette.border, RoundedCornerShape(14.dp))
                    .clickable(remember { MutableInteractionSource() }, null) {},
                false,
            )
        }
    }
}

/** A button of a form; they share the bottom row equally. */
@Composable
fun RowScope.FormButton(
    text: String,
    primary: Boolean = false,
    enabled: Boolean = true,
    danger: Boolean = false,
    busy: Boolean = false,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(8.dp)
    val modifier = Modifier.weight(1f).height(46.dp)
    val content: @Composable RowScope.() -> Unit = {
        if (busy) {
            CircularProgressIndicator(
                Modifier.size(18.dp).padding(end = 2.dp),
                color = LocalContentColor.current,
                strokeWidth = 2.dp,
            )
            Spacer(Modifier.width(8.dp))
        }
        Text(text, maxLines = 1)
    }
    if (primary || danger) {
        val colors =
            if (danger) {
                ButtonDefaults.buttonColors(
                    containerColor = palette.danger,
                    contentColor = Color.White,
                )
            } else {
                ButtonDefaults.buttonColors()
            }
        Button(onClick, modifier, enabled, shape, colors, content = content)
    } else {
        OutlinedButton(
            onClick,
            modifier,
            enabled,
            shape,
            border = BorderStroke(1.dp, palette.inputBorder),
            content = content,
        )
    }
}

/** A question of one sentence, or a short notice. */
@Composable
fun AlertBox(
    title: String,
    onDismiss: (() -> Unit)?,
    buttons: @Composable RowScope.() -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Scrim(onDismiss) {
        BoxWithConstraints(Modifier.fillMaxSize().imePadding(), Alignment.Center) {
            Column(
                Modifier.widthIn(max = 360.dp)
                    .fillMaxWidth(0.88f)
                    .heightIn(max = maxHeight * 0.86f)
                    .clip(RoundedCornerShape(14.dp))
                    .background(palette.background)
                    .border(1.dp, palette.border, RoundedCornerShape(14.dp))
                    .clickable(remember { MutableInteractionSource() }, null) {}
                    .padding(start = 22.dp, end = 14.dp, top = 22.dp, bottom = 10.dp),
            ) {
                Text(
                    title,
                    Modifier.padding(end = 8.dp, bottom = 12.dp),
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Medium,
                )
                Column(
                    Modifier.weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        .padding(end = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    content = content,
                )
                // Long labels go on more than one line.
                FlowRow(
                    Modifier.fillMaxWidth().padding(top = 14.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End),
                    content = buttons,
                )
            }
        }
    }
}

@Composable
fun AlertButton(
    text: String,
    danger: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    TextButton(onClick, enabled = enabled) {
        Text(
            text,
            fontWeight = FontWeight.SemiBold,
            color =
                when {
                    !enabled -> palette.mutedForeground
                    danger -> palette.danger
                    else -> palette.link
                },
        )
    }
}

/**
 * A panel that slides in from the right, like the SplitView of WinRT. A content that scrolls by
 * itself, like a lazy list, turns `scroll` off and fills the panel without padding.
 */
@Composable
fun SidePanel(
    title: String,
    onClose: () -> Unit,
    scroll: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    Scrim(onClose) {
        Column(
            Modifier.align(Alignment.CenterEnd)
                .fillMaxHeight()
                .widthIn(max = 390.dp)
                .fillMaxWidth()
                .background(palette.background)
                .clickable(remember { MutableInteractionSource() }, null) {}
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Row(
                Modifier.fillMaxWidth()
                    .bottomLine(palette.border)
                    .height(56.dp)
                    .padding(start = 18.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(title, Modifier.weight(1f), fontSize = 20.sp, fontWeight = FontWeight.Medium)
                IconAction(R.drawable.ic_x, R.string.button_close, onClose)
            }
            if (scroll) {
                Column(
                    Modifier.weight(1f)
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 18.dp, vertical = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    content = content,
                )
            } else {
                Column(Modifier.weight(1f).fillMaxWidth(), content = content)
            }
        }
    }
}

/** A field with its label above and, if its content is wrong, the reason below. */
@Composable
fun Field(label: String, error: String? = null, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
        Text(label, fontSize = 13.sp, color = palette.mutedForeground)
        content()
        if (error != null) ErrorText(error)
    }
}

@Composable
fun ErrorText(text: String) {
    Text(text, fontSize = 14.sp, color = palette.danger)
}

@Composable
fun Note(text: String) {
    Text(text, fontSize = 14.sp, color = palette.mutedForeground)
}

@Composable
fun TextInput(
    value: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    isError: Boolean = false,
    hint: String? = null,
    keyboard: KeyboardOptions = KeyboardOptions.Default,
    /** A password, hidden until the user asks to see it. */
    secret: Boolean = false,
    /** More than one shows several lines and lets Enter start a new one. */
    lines: Int = 1,
    actions: KeyboardActions = KeyboardActions.Default,
    /** The language of the book, for a text in it. */
    native: Language? = null,
) {
    var shown by remember { mutableStateOf(false) }
    val style = LocalTextStyle.current
    OutlinedTextField(
        value,
        onChange,
        modifier.fillMaxWidth(),
        enabled = enabled,
        textStyle = if (native != null) style.native(native) else style,
        singleLine = lines == 1,
        minLines = lines,
        keyboardActions = actions,
        isError = isError,
        placeholder = hint?.let { { Text(it) } },
        trailingIcon =
            if (secret) {
                {
                    val (icon, label) =
                        if (shown) R.drawable.ic_eye_off to R.string.input_hide_password
                        else R.drawable.ic_eye to R.string.input_show_password
                    IconButton({ shown = !shown }) { Ic(icon, stringResource(label)) }
                }
            } else null,
        visualTransformation =
            if (secret && !shown) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions =
            if (secret)
                keyboard.copy(keyboardType = KeyboardType.Password, autoCorrectEnabled = false)
            else keyboard,
        shape = RoundedCornerShape(8.dp),
    )
}

/** Looks like an input; tapping it opens [onClick], such as a date picker. */
@Composable
private fun InputBox(
    text: String,
    enabled: Boolean,
    @DrawableRes icon: Int,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Row(
        modifier
            .fillMaxWidth()
            .height(56.dp)
            .clip(RoundedCornerShape(8.dp))
            .border(1.dp, palette.inputBorder, RoundedCornerShape(8.dp))
            .clickable(enabled, role = Role.Button, onClick = onClick)
            .alpha(if (enabled) 1f else 0.5f)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Ic(icon)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateField(
    date: Date,
    onChange: (Date) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    var open by remember { mutableStateOf(false) }
    InputBox(dateText(date), enabled, R.drawable.ic_calendar, modifier) { open = true }
    if (!open) return
    val day = date.toLocalDate() ?: LocalDate.now()
    val state = rememberDatePickerState(day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli())
    DatePickerDialog(
        onDismissRequest = { open = false },
        confirmButton = {
            TextButton({
                state.selectedDateMillis?.let {
                    onChange(Date.of(Instant.ofEpochMilli(it).atZone(ZoneOffset.UTC).toLocalDate()))
                }
                open = false
            }) {
                Text(stringResource(R.string.button_ok))
            }
        },
        dismissButton = {
            TextButton({ open = false }) { Text(stringResource(R.string.button_cancel)) }
        },
    ) {
        DatePicker(state, showModeToggle = true)
    }
}

/** One of several, from a menu. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Choice(
    options: List<String>,
    selected: Int?,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    hint: String? = null,
    isError: Boolean = false,
) {
    var open by remember { mutableStateOf(false) }
    ExposedDropdownMenuBox(open, { open = it && enabled }, modifier) {
        OutlinedTextField(
            selected?.let { options.getOrNull(it) } ?: "",
            {},
            Modifier.menuAnchor(ExposedDropdownMenuAnchorType.PrimaryNotEditable, enabled)
                .fillMaxWidth(),
            enabled = enabled,
            readOnly = true,
            singleLine = true,
            isError = isError,
            placeholder = hint?.let { { Text(it) } },
            trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(open) },
            shape = RoundedCornerShape(8.dp),
        )
        ExposedDropdownMenu(open, { open = false }, border = BorderStroke(1.dp, palette.border)) {
            options.forEachIndexed { i, option ->
                DropdownMenuItem(
                    text = { Text(option, maxLines = 2, overflow = TextOverflow.Ellipsis) },
                    onClick = {
                        onSelect(i)
                        open = false
                    },
                )
            }
        }
    }
}

/** A few choices side by side. */
@Composable
fun Segments(
    options: List<String>,
    selected: Int,
    onSelect: (Int) -> Unit,
    enabled: Boolean = true,
) {
    // Disabled buttons keep their colors and the whole row fades, as other inputs do.
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().alpha(if (enabled) 1f else 0.5f)) {
        options.forEachIndexed { i, option ->
            SegmentedButton(
                selected = i == selected,
                onClick = { onSelect(i) },
                shape =
                    SegmentedButtonDefaults.itemShape(i, options.size, RoundedCornerShape(8.dp)),
                enabled = enabled,
                icon = {},
                colors =
                    SegmentedButtonDefaults.colors(
                        activeContainerColor = palette.primary,
                        activeContentColor = palette.primaryForeground,
                        activeBorderColor = palette.inputBorder,
                        inactiveContainerColor = Color.Transparent,
                        inactiveContentColor = palette.foreground,
                        inactiveBorderColor = palette.inputBorder,
                        disabledActiveContainerColor = palette.primary,
                        disabledActiveContentColor = palette.primaryForeground,
                        disabledActiveBorderColor = palette.inputBorder,
                        disabledInactiveContainerColor = Color.Transparent,
                        disabledInactiveContentColor = palette.foreground,
                        disabledInactiveBorderColor = palette.inputBorder,
                    ),
            ) {
                Text(option, maxLines = 1)
            }
        }
    }
}

@Composable
fun CheckRow(
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Row(
        modifier
            .heightIn(min = 44.dp)
            .toggleable(checked, enabled = enabled, role = Role.Checkbox, onValueChange = onChange),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Checkbox(checked, null, enabled = enabled)
        Text(label)
    }
}

@Composable
fun RadioRow(selected: Boolean, onClick: () -> Unit, label: String) {
    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = 44.dp)
            .selectable(selected, role = Role.RadioButton, onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        RadioButton(selected, null)
        Text(label)
    }
}

/** A label on the left and its value on the right. */
@Composable
fun Detail(label: String, value: @Composable () -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
        Text(label, Modifier.width(110.dp), color = palette.mutedForeground)
        Box(Modifier.weight(1f)) { value() }
    }
}

@Composable
fun Busy(text: String) {
    Column(Modifier.fillMaxWidth()) {
        androidx.compose.material3.LinearProgressIndicator(Modifier.fillMaxWidth().height(3.dp))
        Text(text, Modifier.padding(12.dp), color = palette.mutedForeground)
    }
}

@Composable fun Divider() = HorizontalDivider(color = palette.border)
