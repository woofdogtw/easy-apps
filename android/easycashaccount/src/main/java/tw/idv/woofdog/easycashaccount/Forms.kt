// The forms and questions, and what they do. Errors are shown inside the form, so that nothing the
// user has entered is lost.
package tw.idv.woofdog.easycashaccount

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.math.BigDecimal
import tw.idv.woofdog.easycashaccount.ledger.Access
import tw.idv.woofdog.easycashaccount.ledger.Conditions
import tw.idv.woofdog.easycashaccount.ledger.Database
import tw.idv.woofdog.easycashaccount.ledger.Date
import tw.idv.woofdog.easycashaccount.ledger.DbFile
import tw.idv.woofdog.easycashaccount.ledger.Entry
import tw.idv.woofdog.easycashaccount.ledger.Inserted
import tw.idv.woofdog.easycashaccount.ledger.Kind
import tw.idv.woofdog.easycashaccount.ledger.LedgerException
import tw.idv.woofdog.easycashaccount.ledger.Money
import tw.idv.woofdog.easycashaccount.ledger.Transaction
import tw.idv.woofdog.easycashaccount.ledger.create
import tw.idv.woofdog.easycashaccount.ledger.delete
import tw.idv.woofdog.easycashaccount.ledger.exists
import tw.idv.woofdog.easycashaccount.ledger.fileName
import tw.idv.woofdog.easycashaccount.ledger.rename
import tw.idv.woofdog.easycashaccount.ledger.search
import tw.idv.woofdog.easycashaccount.ledger.typesIn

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

// ---- Transactions ----

enum class ItemMode {
    CREATE,
    CREATE_AS,
    MODIFY,
    DELETE,
    VIEW,
}

class ItemForm(
    mode: ItemMode,
    original: Transaction?,
    val file: File,
    /** With the type of the transaction, even if it is no longer in the list. */
    val types: List<String>,
) : Form() {
    var mode by mutableStateOf(mode)
    var original by mutableStateOf(original)
    var date by mutableStateOf(Date.today())
    var typeIndex by mutableStateOf<Int?>(null)
    var kind by mutableStateOf(Kind.EXPENSE)
    var money by mutableStateOf("")
    var descript by mutableStateOf("")
    var location by mutableStateOf("")
    /** Errors are only shown after the first attempt to save. */
    var checked by mutableStateOf(false)

    val isNew
        get() = mode == ItemMode.CREATE || mode == ItemMode.CREATE_AS

    init {
        original?.entry?.let { e ->
            if (!isNew) date = e.date
            typeIndex = types.indexOf(e.typeName).takeIf { it >= 0 }
            kind = e.kind
            money = Money.plain(e.money)
            // The fields have one line only.
            descript = singleLine(e.descript)
            location = singleLine(e.location)
        }
    }

    /** The stored amount is accepted even if it could not be entered. */
    private fun moneyChanged(): Boolean =
        original?.let { Money.plain(it.entry.money) != money.trim() } ?: true

    fun moneyError(): Txt? {
        if (!moneyChanged() || (!checked && money.isBlank())) return null
        return Money.parse(money).error?.let(::moneyErrorTxt)
    }

    fun entry(): Entry? {
        val old = original?.entry
        // An untouched field keeps the stored value, which may not fit into the field.
        fun keep(new: String, old: String?) =
            if (old != null && singleLine(old) == singleLine(new)) old else new.trim()
        val amount =
            if (old != null && !moneyChanged()) old.money
            else Money.parse(money).value ?: return null
        return Entry(
            date,
            types.getOrNull(typeIndex ?: return null) ?: return null,
            kind,
            amount,
            keep(descript, old?.descript),
            keep(location, old?.location),
        )
    }

    /** Only the date is kept for the next transaction. */
    fun clear() {
        original = null
        mode = ItemMode.CREATE
        checked = false
        money = ""
        descript = ""
        location = ""
        typeIndex = null
        kind = Kind.EXPENSE
    }
}

fun AppModel.openItem(mode: ItemMode, transaction: Transaction? = null) {
    val book = book ?: return
    val original =
        if (mode == ItemMode.CREATE) null else transaction ?: book.list?.selection ?: return
    var types = book.types
    if (original != null && original.entry.typeName !in types) {
        types = types + original.entry.typeName
    }
    form = ItemForm(mode, original, book.file.file, types)
}

fun AppModel.submit(form: ItemForm) {
    form.checked = true
    val mode = form.mode
    val entry =
        if (mode == ItemMode.DELETE) form.original?.entry ?: return else form.entry() ?: return
    val no = form.original?.no
    val file = form.file
    start(
        form.work,
        job = { cancel, _ ->
            Database.open(file).use { db ->
                when {
                    mode == ItemMode.MODIFY && no != null ->
                        no.also { db.update(it, entry, cancel) }
                    mode == ItemMode.DELETE && no != null -> no.also { db.delete(it, cancel) }
                    else -> db.add(entry, cancel)
                }
            }
        },
    ) {
        saved(form, Transaction(it, entry))
    }
}

private fun AppModel.saved(form: ItemForm, t: Transaction) {
    val args = arrayOf("name" to singleLine(t.entry.typeName), "money" to amount(t.entry.money))
    val mode = form.mode
    say(
        when (mode) {
            ItemMode.MODIFY -> txt(R.string.item_modified, *args)
            ItemMode.DELETE -> txt(R.string.item_deleted, *args)
            else -> txt(R.string.item_created, *args)
        },
    )
    changed(form.file) { book ->
        val page = book.base ?: return@changed
        page.selected = null
        when (mode) {
            ItemMode.DELETE -> page.content = page.content.remove(t.no)
            ItemMode.MODIFY -> {
                page.content = page.content.replace(t)
                page.scroll = Scroll.Reveal(t.no)
            }
            else -> {
                page.content = page.content.insert(t)
                // A copy is put beside the original; a new one is usually the newest.
                page.scroll = if (mode == ItemMode.CREATE_AS) Scroll.Reveal(t.no) else Scroll.End
            }
        }
    }
    if (form.isNew && settings.keepAdding) form.clear() else close(form)
}

// ---- Files ----

sealed interface FileMode {
    data object Create : FileMode

    class Rename(val file: DbFile) : FileMode

    class Descript(val file: DbFile) : FileMode

    class SaveAs(val types: List<String>, val transactions: List<Transaction>) : FileMode
}

class FileForm(val mode: FileMode, private val taken: Set<String>, name: String, descript: String) :
    Form() {
    var name by mutableStateOf(name)
    var descript by mutableStateOf(descript)

    /** The name to write to, or why the input cannot be used. */
    fun fileName(): Result<String> = runCatching {
        val name = fileName(name)
        if (name.lowercase() in taken) throw LedgerException.FileExists()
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

/** Saves the whole page, regardless of the display range. */
fun AppModel.saveAs() {
    val book = book ?: return
    val page = book.list ?: return
    val all = page.content.all
    openFileForm(FileMode.SaveAs(if (page.found) typesIn(all) else book.types, all))
}

fun AppModel.submit(form: FileForm) {
    val name = form.fileName().getOrNull()
    val descript = form.descript.trim()
    when (val mode = form.mode) {
        FileMode.Create -> write(form, name ?: return, descript, emptyList(), emptyList(), false)
        is FileMode.SaveAs ->
            write(form, name ?: return, descript, mode.types, mode.transactions, true)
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
    types: List<String>,
    transactions: List<Transaction>,
    saving: Boolean,
) {
    val folder = paths.databases
    start(
        form.work,
        transactions.size,
        job = { cancel, progress ->
            folder.mkdirs()
            if (exists(folder, name)) throw LedgerException.FileExists()
            create(File(folder, name), descript, types, transactions, cancel, progress)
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

// ---- Types ----

sealed interface TypeMode {
    data object Create : TypeMode

    class Modify(val from: String) : TypeMode

    class Delete(val name: String) : TypeMode
}

class TypeForm(val mode: TypeMode, val file: File, types: List<String>, val usage: Int) : Form() {
    var types by mutableStateOf(types)
    var name by
        mutableStateOf(
            when (mode) {
                TypeMode.Create -> ""
                is TypeMode.Modify -> mode.from
                is TypeMode.Delete -> mode.name
            },
        )
    /** Asks before the type is merged with another one. */
    var merging by mutableStateOf(false)

    val value
        get() = name.trim()

    val exists
        get() = value in types

    fun ready(): Boolean =
        when (mode) {
            TypeMode.Create -> value.isNotEmpty() && !exists
            is TypeMode.Modify -> value.isNotEmpty() && value != mode.from
            is TypeMode.Delete -> usage == 0
        }

    override fun stepBack(): Boolean = merging.also { merging = false }
}

fun AppModel.openType(mode: TypeMode) {
    val book = book ?: return
    val name =
        when (mode) {
            TypeMode.Create -> ""
            is TypeMode.Modify -> mode.from
            is TypeMode.Delete -> mode.name
        }
    form = TypeForm(mode, book.file.file, book.types, book.usage(name))
}

fun AppModel.submit(form: TypeForm) {
    val value = form.value
    val file = form.file
    when (val mode = form.mode) {
        TypeMode.Create ->
            start(
                form.work,
                job = { cancel, _ -> Database.open(file).use { it.addType(value, cancel) } },
            ) {
                form.types = form.types + value
                publish(form, txt(R.string.type_created, "name" to singleLine(value))) {
                    it + value
                }
                if (settings.keepAddingTypes) form.name = "" else close(form)
            }
        is TypeMode.Modify ->
            if (form.exists && !form.merging) {
                form.merging = true
            } else {
                val merge = form.merging
                start(
                    form.work,
                    job = { cancel, _ ->
                        Database.open(file).use { it.renameType(mode.from, value, merge, cancel) }
                    },
                ) {
                    changed(file) { book ->
                        book.base?.let { it.content = it.content.renameType(mode.from, value) }
                    }
                    publish(form, txt(R.string.type_modified, "name" to singleLine(value))) {
                        it.filter { t -> t != mode.from && t != value } + value
                    }
                    close(form)
                }
            }
        is TypeMode.Delete ->
            start(
                form.work,
                job = { cancel, _ -> Database.open(file).use { it.deleteType(mode.name, cancel) } },
            ) {
                publish(form, txt(R.string.type_deleted, "name" to singleLine(mode.name))) {
                    it - mode.name
                }
                close(form)
            }
    }
}

/** Tells the user and the list of types what has changed. */
private fun AppModel.publish(
    form: TypeForm,
    message: Txt,
    change: (List<String>) -> List<String>,
) {
    say(message)
    changed(form.file) { book ->
        book.types = sorted(change(book.types))
        if (book.pages.size == 1) book.tab = 1
    }
}

// ---- Search and display range ----

/** The conditions in the order in which they are shown. */
enum class Part {
    DATE,
    TYPE,
    KIND,
    MONEY,
    DESCRIPT,
    LOCATION,
}

class FindForm : Form() {
    var any by mutableStateOf(false)
    /** Which conditions are used. */
    val used = mutableStateListOf(*Array(Part.entries.size) { false })
    var from by mutableStateOf(firstOfMonth(Date.today()))
    var to by mutableStateOf(Date.today())
    var typeName by mutableStateOf("")
    var kind by mutableStateOf(Kind.EXPENSE)
    var moneyFrom by mutableStateOf("")
    var moneyTo by mutableStateOf("")
    var descript by mutableStateOf("")
    var location by mutableStateOf("")
    /** The reason is only shown after the first attempt. */
    var error by mutableStateOf<Txt?>(null)

    fun use(part: Part, on: Boolean) {
        used[part.ordinal] = on
        error = null
    }

    /** Filling in a field means that its condition is wanted. */
    fun typed(part: Part, value: String) {
        if (value.isNotEmpty()) use(part, true)
    }

    fun conditions(): Conditions {
        fun fail(id: Int): Nothing = throw ConditionException(txt(id))
        fun text(value: String) = value.trim().ifEmpty { fail(R.string.find_no_text) }
        fun amount(value: String): BigDecimal {
            val result = Money.parse(value)
            return result.value ?: throw ConditionException(moneyErrorTxt(result.error!!))
        }
        var c = Conditions(any = any)
        for (part in Part.entries.filter { used[it.ordinal] }) {
            c =
                when (part) {
                    Part.DATE -> c.copy(date = ordered(from, to))
                    Part.TYPE -> c.copy(typeName = text(typeName))
                    Part.KIND -> c.copy(kind = kind)
                    Part.MONEY -> c.copy(money = ordered(amount(moneyFrom), amount(moneyTo)))
                    Part.DESCRIPT -> c.copy(descript = text(descript))
                    Part.LOCATION -> c.copy(location = text(location))
                }
        }
        if (!used.contains(true)) fail(R.string.find_no_condition)
        return c
    }
}

class ConditionException(val reason: Txt) : Exception()

/** The two ends may be entered in any order. */
private fun <T : Comparable<T>> ordered(a: T, b: T): ClosedRange<T> = if (a <= b) a..b else b..a

fun AppModel.submit(form: FindForm) {
    val conditions =
        try {
            form.conditions()
        } catch (e: ConditionException) {
            form.error = e.reason
            return
        }
    // All transactions are searched, not only those in the display range.
    val page = book?.list ?: return
    showFound(search(page.content.all, conditions))
    close(form)
}

fun firstOfMonth(date: Date) = Date(date.value - date.day + 1)

fun lastOfMonth(date: Date): Date =
    date.toLocalDate()?.let { Date.of(it.withDayOfMonth(it.lengthOfMonth())) } ?: date

fun monthBefore(date: Date): Date =
    if (date.month == 1) Date((date.year - 1) * 10000 + 1201)
    else Date(date.year * 10000 + (date.month - 1) * 100 + 1)

class RangeForm(from: Date, to: Date) : Form() {
    var from by mutableStateOf(from)
    var to by mutableStateOf(to)
}

fun AppModel.openRange() {
    val page = book?.list ?: return
    val today = Date.today()
    val range = page.content.range
    form =
        RangeForm(
            range?.start ?: firstOfMonth(today),
            range?.endInclusive ?: lastOfMonth(today),
        )
}

fun AppModel.submit(form: RangeForm) {
    if (form.from > form.to) return
    setRange(form.from..form.to)
    close(form)
}

// ---- Import ----

class Plan(
    val from: String,
    val types: List<String>,
    val transactions: List<Transaction>,
    val preview: Inserted,
) {
    val isEmpty
        get() = preview == Inserted()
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
                val (types, list) =
                    Database.open(source.file).use { it.types() to it.transactions(cancel) }
                val preview = Database.open(to).use { it.previewImport(types, list, cancel) }
                Plan(name, types, list, preview)
            },
        ) {
            form.plan = it
        }
        return
    }
    start(
        form.work,
        job = { cancel, _ ->
            Database.open(to).use { it.import(plan.types, plan.transactions, cancel) }
        },
    ) { inserted ->
        val added = inserted.transactions
        say(
            txt(
                R.string.import_done,
                "added" to amount(added.toBigDecimal()),
                "skipped" to amount((plan.transactions.size - added).toBigDecimal()),
            ),
        )
        close(form)
        if (book?.file?.file == to) reloadBook()
    }
}

// ---- Replacing files ----

class OverwriteForm(val names: List<String>, val confirm: () -> Unit) : Form()
