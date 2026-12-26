// The forms and questions, and what they do. Errors are shown inside the form, so that nothing the
// user has entered is lost.
package tw.idv.woofdog.easyhealthrecord

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.math.BigDecimal
import tw.idv.woofdog.easyhealthrecord.health.Access
import tw.idv.woofdog.easyhealthrecord.health.Database
import tw.idv.woofdog.easyhealthrecord.health.Date
import tw.idv.woofdog.easyhealthrecord.health.DbFile
import tw.idv.woofdog.easyhealthrecord.health.Entry
import tw.idv.woofdog.easyhealthrecord.health.HealthException
import tw.idv.woofdog.easyhealthrecord.health.Inserted
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.Meal
import tw.idv.woofdog.easyhealthrecord.health.Moment
import tw.idv.woofdog.easyhealthrecord.health.NumberError
import tw.idv.woofdog.easyhealthrecord.health.NumberResult
import tw.idv.woofdog.easyhealthrecord.health.Numbers
import tw.idv.woofdog.easyhealthrecord.health.Record
import tw.idv.woofdog.easyhealthrecord.health.Records
import tw.idv.woofdog.easyhealthrecord.health.create
import tw.idv.woofdog.easyhealthrecord.health.delete
import tw.idv.woofdog.easyhealthrecord.health.exists
import tw.idv.woofdog.easyhealthrecord.health.fileName
import tw.idv.woofdog.easyhealthrecord.health.latest
import tw.idv.woofdog.easyhealthrecord.health.rename

sealed class Form {
    val work = Work()

    /** Returns to the previous step of the form, if there is one. */
    open fun stepBack(): Boolean = false
}

/** Cancel, the back key and tapping beside a question all come here. */
fun AppModel.dismiss(form: Form) {
    when {
        form is SyncForm -> leaveSync(form)
        form is LoginForm -> closeLogin(form)
        form.work.running -> form.work.stop()
        form.stepBack() -> form.work.error = null
        else -> close(form)
    }
}

fun AppModel.close(form: Form) {
    if (this.form === form) this.form = null
}

// ---- A question with buttons ----

class Choice(val label: Txt, val danger: Boolean = false, val run: () -> Unit)

class Notice(val title: Txt, val text: Txt, val choices: List<Choice> = emptyList()) : Form()

// ---- Records ----

enum class RecordMode {
    CREATE,
    CREATE_AS,
    MODIFY,
    DELETE,
    VIEW,
}

class RecordForm(
    val mode: RecordMode,
    val kind: Kind,
    /** What the form was opened for. */
    val original: Record?,
    val file: File,
    /** The values of the last time, shown when a new record is created. */
    val latest: List<BigDecimal?>,
) : Form() {
    var date by mutableStateOf(Date.today())
    var hour by mutableIntStateOf(0)
    var minute by mutableIntStateOf(0)
    val values = mutableStateListOf(*Array(kind.fields.size) { "" })
    var meal by mutableStateOf(Meal.NORMAL)
    var comment by mutableStateOf("")

    val isNew
        get() = mode == RecordMode.CREATE || mode == RecordMode.CREATE_AS

    init {
        val e = original?.entry
        val time = if (e != null && !isNew) e.time else Moment.now()
        date = time.date
        hour = time.hour.toInt()
        minute = time.minute.toInt()
        if (e != null) {
            e.values.forEachIndexed { i, v -> if (i < values.size) values[i] = Numbers.plain(v) }
            meal = e.meal
            // The field has one line only.
            comment = singleLine(e.comment)
        }
    }

    /** An untouched field keeps the stored value, which may not fit into the field. */
    fun value(i: Int): NumberResult {
        val input = values[i]
        val field = kind.fields[i]
        val old = original?.entry?.values?.getOrNull(i)
        if (old != null && Numbers.plain(old) == input.trim()) {
            if (!(field.required && old.signum() == 0)) return NumberResult.ok(old)
        }
        return Numbers.parse(input, field)
    }

    /** What is missing is explained below the fields, not at each of them. */
    fun valueError(i: Int): Txt? =
        if (values[i].isBlank()) null else value(i).error?.let(::numberErrorTxt)

    /** What is still missing, or a doubtful value that can be saved nevertheless. */
    fun hint(): Pair<Txt, Boolean>? {
        val results = kind.fields.indices.map(::value)
        if (results.any { it.error == NumberError.MISSING }) {
            return txt(requiredRes(kind)) to false
        }
        if (kind != Kind.PRESSURE) return null
        val systolic = results[0].value ?: return null
        val diastolic = results[1].value ?: return null
        return if (diastolic >= systolic) txt(R.string.record_swapped) to true else null
    }

    fun entry(): Entry? {
        val moment = Moment.of(date, hour, minute)
        val old = original?.entry
        // The seconds of other versions stay too.
        val unchanged =
            old?.time?.takeIf {
                !isNew && it.date == date && it.hour.toInt() == hour && it.minute.toInt() == minute
            }
        val values = kind.fields.indices.map { value(it).value ?: return null }
        val text =
            if (old != null && singleLine(old.comment) == singleLine(comment)) old.comment
            else comment.trim()
        return Entry(
            unchanged ?: moment,
            values,
            if (kind == Kind.GLUCOSE) meal else Meal.NORMAL,
            text,
        )
    }
}

fun requiredRes(kind: Kind): Int =
    when (kind) {
        Kind.WEIGHT -> R.string.required_weight
        Kind.PRESSURE -> R.string.required_pressure
        Kind.GLUCOSE -> R.string.required_glucose
    }

fun AppModel.openRecord(mode: RecordMode, record: Record? = null) {
    val book = book ?: return
    val page = book.list ?: return
    val original = if (mode == RecordMode.CREATE) null else record ?: page.selection ?: return
    val last = if (mode == RecordMode.CREATE) latest(page.kind, page.content.all) else emptyList()
    form = RecordForm(mode, page.kind, original, book.file.file, last)
}

fun AppModel.submit(form: RecordForm) {
    val mode = form.mode
    val entry =
        if (mode == RecordMode.DELETE) form.original?.entry ?: return else form.entry() ?: return
    val id = form.original?.id
    val (file, kind) = form.file to form.kind
    start(
        form.work,
        job = { cancel, _ ->
            Database.open(file).use { db ->
                when {
                    mode == RecordMode.MODIFY && id != null ->
                        id.also { db.update(kind, it, entry, cancel) }
                    mode == RecordMode.DELETE && id != null ->
                        id.also { db.delete(kind, it, cancel) }
                    else -> db.add(kind, entry, cancel)
                }
            }
        },
    ) {
        saved(form, Record(it, entry))
    }
}

private fun AppModel.saved(form: RecordForm, r: Record) {
    val args =
        arrayOf("kind" to txt(kindRes(form.kind)), "value" to brief(form.kind, r.entry.values))
    val mode = form.mode
    say(
        when (mode) {
            RecordMode.MODIFY -> txt(R.string.record_modified, *args)
            RecordMode.DELETE -> txt(R.string.record_deleted, *args)
            else -> txt(R.string.record_created, *args)
        },
    )
    changed(form.file) { book ->
        val page = book.page(form.kind) ?: return@changed
        page.selected = null
        when (mode) {
            RecordMode.DELETE -> page.content = page.content.remove(r.id)
            RecordMode.MODIFY -> {
                page.content = page.content.replace(r)
                page.scroll = Scroll.Reveal(r.id)
            }
            else -> {
                page.content = page.content.insert(r)
                page.byMonth = false
                // A copy is put beside the original; a new one is usually the newest.
                page.scroll = if (mode == RecordMode.CREATE_AS) Scroll.Reveal(r.id) else Scroll.End
            }
        }
    }
    close(form)
}

// ---- Files ----

sealed interface FileMode {
    data object Create : FileMode

    class Rename(val file: DbFile) : FileMode

    class Descript(val file: DbFile) : FileMode

    class SaveAs(val records: Records) : FileMode
}

class FileForm(val mode: FileMode, private val taken: Set<String>, name: String, descript: String) :
    Form() {
    var name by mutableStateOf(name)
    var descript by mutableStateOf(descript)

    /** The name to write to, or why the input cannot be used. */
    fun fileName(): Result<String> = runCatching {
        val name = fileName(name)
        if (name.lowercase() in taken) throw HealthException.FileExists()
        name
    }

    fun nameError(): Txt? =
        if (name.isBlank() || work.running) null else fileName().exceptionOrNull()?.let(::errorTxt)

    fun ready(): Boolean =
        when (mode) {
            is FileMode.Descript -> true
            is FileMode.Rename -> fileName().getOrNull()?.let { it != mode.file.name } ?: false
            else -> fileName().isSuccess
        }
}

fun AppModel.openFileForm(mode: FileMode) {
    val own = (mode as? FileMode.Rename)?.file?.name?.lowercase()
    val taken = files.orEmpty().map { it.name.lowercase() }.filter { it != own }.toSet()
    val (name, descript) =
        when (mode) {
            is FileMode.Rename -> mode.file.name to ""
            is FileMode.Descript -> "" to mode.file.info.descript
            is FileMode.SaveAs -> "" to (book?.file?.info?.descript ?: "")
            FileMode.Create -> "" to ""
        }
    form = FileForm(mode, taken, name, descript)
}

/** Saves every record, regardless of the display range. */
fun AppModel.saveAs() {
    val book = book?.takeIf { it.isReady } ?: return
    var records = Records()
    for (page in book.pages) records = records.with(page.kind, page.content.all)
    openFileForm(FileMode.SaveAs(records))
}

fun AppModel.submit(form: FileForm) {
    val name = form.fileName().getOrNull()
    val descript = form.descript.trim()
    when (val mode = form.mode) {
        FileMode.Create -> write(form, name ?: return, descript, Records(), false)
        is FileMode.SaveAs -> write(form, name ?: return, descript, mode.records, true)
        is FileMode.Rename ->
            start(form.work, job = { _, _ -> rename(mode.file.file, name ?: "") }) { to ->
                book
                    ?.takeIf { it.file.file == mode.file.file }
                    ?.let {
                        it.file = it.file.copy(file = to, name = to.name)
                    }
                finish(form, txt(R.string.file_changed), null)
            }
        is FileMode.Descript ->
            start(
                form.work,
                job = { cancel, _ ->
                    Database.open(mode.file.file).use { it.setDescript(descript, cancel) }
                },
            ) {
                finish(form, txt(R.string.file_changed), null)
            }
    }
}

private fun AppModel.write(
    form: FileForm,
    name: String,
    descript: String,
    records: Records,
    saving: Boolean,
) {
    val folder = paths.databases
    start(
        form.work,
        records.count,
        job = { cancel, progress ->
            folder.mkdirs()
            if (exists(folder, name)) throw HealthException.FileExists()
            create(File(folder, name), descript, records, cancel, progress)
        },
    ) {
        val message =
            txt(if (saving) R.string.file_saved else R.string.file_created, "name" to name)
        // A new database is opened right away; a copy is not, like in the original.
        finish(form, message, if (saving) null else File(folder, name))
    }
}

private fun AppModel.finish(form: Form, message: Txt, select: File?) {
    say(message)
    close(form)
    picked = null
    reloadFiles(select)
}

class DeleteFilesForm(val files: List<DbFile>) : Form()

fun AppModel.submit(form: DeleteFilesForm) {
    val targets = form.files.map { it.file }
    // Stop reading the file first.
    if (book?.file?.file in targets) closeBook()
    picked = null
    start(
        form.work,
        job = { _, _ ->
            // Deletes as many files as possible. The first error is reported at the end.
            var error: Throwable? = null
            for (file in targets) {
                try {
                    delete(file)
                } catch (e: Exception) {
                    if (error == null) error = e
                }
            }
            error?.let { throw it }
            targets.size
        },
    ) {
        finish(form, txt(R.string.file_deleted, "count" to it), null)
    }
}

// ---- Display range ----

fun firstOfMonth(date: Date) = Date(date.value - date.day + 1)

fun lastOfMonth(date: Date): Date =
    date.toLocalDate()?.let { Date.of(it.withDayOfMonth(it.lengthOfMonth())) } ?: date

/** The first of a number of days that end with [last]. */
fun daysUntil(last: Date, days: Long): Date =
    last.toLocalDate()?.let { Date.of(it.minusDays(days - 1)) } ?: last

class RangeForm(from: Date, to: Date) : Form() {
    var from by mutableStateOf(from)
    var to by mutableStateOf(to)
}

/** Without a range, from the first to the last record of the tab. */
fun AppModel.openRange() {
    val page = book?.list ?: return
    val range = page.content.range
    val all = page.content.all
    val day = { r: Record? -> r?.entry?.time?.date ?: Date.today() }
    form =
        RangeForm(
            range?.start ?: day(all.firstOrNull()),
            range?.endInclusive ?: day(all.lastOrNull()),
        )
}

fun AppModel.submit(form: RangeForm) {
    if (form.from > form.to) return
    setRange(form.from..form.to)
    close(form)
}

// ---- Import ----

class Plan(val from: String, val records: Records, val preview: Inserted) {
    val isEmpty
        get() = preview.total == 0
}

class ImportForm(val file: File, val to: String, val sources: List<DbFile>) : Form() {
    var source by mutableStateOf<Int?>(null)
    var plan by mutableStateOf<Plan?>(null)

    fun ready(): Boolean = plan?.let { !it.isEmpty } ?: (source != null)

    override fun stepBack(): Boolean = (plan != null).also { plan = null }
}

fun importName(res: android.content.res.Resources, file: DbFile): String =
    "${res.descript(file.info.descript)} (${file.name})"

fun AppModel.openImport(res: android.content.res.Resources) {
    val book = book ?: return
    val path = book.file.file
    val sources = files.orEmpty().filter { it.file != path && it.info.access != Access.TOO_NEW }
    form = ImportForm(path, importName(res, book.file), sources)
}

fun AppModel.submit(form: ImportForm, res: android.content.res.Resources) {
    val plan = form.plan
    val to = form.file
    if (plan == null) {
        val source = form.sources.getOrNull(form.source ?: return) ?: return
        val name = importName(res, source)
        start(
            form.work,
            job = { cancel, _ ->
                val records = Database.open(source.file).use { it.all(cancel) }
                val preview = Database.open(to).use { it.previewImport(records, cancel) }
                Plan(name, records, preview)
            },
        ) {
            form.plan = it
        }
        return
    }
    start(
        form.work,
        plan.records.count,
        job = { cancel, progress ->
            Database.open(to).use { it.import(plan.records, cancel, progress) }
        },
    ) { inserted ->
        val added = inserted.total
        say(
            txt(
                R.string.import_done,
                "added" to count(added),
                "skipped" to count(plan.records.count - added),
            ),
        )
        close(form)
        if (book?.file?.file == to) reloadBook()
    }
}

// ---- Replacing files ----

class OverwriteForm(val names: List<String>, val confirm: () -> Unit) : Form()
