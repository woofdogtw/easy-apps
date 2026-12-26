// The forms and questions, and what they do. Errors are shown inside the form, so that nothing the
// user has entered is lost. They follow rust/apps/easyvocabook/src/ui/dialogs.
package tw.idv.woofdog.easyvocabook

import android.content.res.Resources
import androidx.compose.foundation.ScrollState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import tw.idv.woofdog.easyvocabook.vocab.Access
import tw.idv.woofdog.easyvocabook.vocab.Condition
import tw.idv.woofdog.easyvocabook.vocab.Database
import tw.idv.woofdog.easyvocabook.vocab.Date
import tw.idv.woofdog.easyvocabook.vocab.DbFile
import tw.idv.woofdog.easyvocabook.vocab.Entry
import tw.idv.woofdog.easyvocabook.vocab.Form as WordFormValue
import tw.idv.woofdog.easyvocabook.vocab.Imported
import tw.idv.woofdog.easyvocabook.vocab.Info
import tw.idv.woofdog.easyvocabook.vocab.Kinds
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Needle
import tw.idv.woofdog.easyvocabook.vocab.QuizKind
import tw.idv.woofdog.easyvocabook.vocab.Search
import tw.idv.woofdog.easyvocabook.vocab.Sentence
import tw.idv.woofdog.easyvocabook.vocab.Transitivity
import tw.idv.woofdog.easyvocabook.vocab.VerbGroup
import tw.idv.woofdog.easyvocabook.vocab.VocabException
import tw.idv.woofdog.easyvocabook.vocab.Word
import tw.idv.woofdog.easyvocabook.vocab.create
import tw.idv.woofdog.easyvocabook.vocab.delete
import tw.idv.woofdog.easyvocabook.vocab.exists
import tw.idv.woofdog.easyvocabook.vocab.fileName
import tw.idv.woofdog.easyvocabook.vocab.rename
import tw.idv.woofdog.easyvocabook.vocab.splitTags
import tw.idv.woofdog.easyvocabook.vocab.suggest
import tw.idv.woofdog.easyvocabook.vocab.tags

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

// ---- Words ----

enum class WordMode {
    CREATE,
    CREATE_AS,
    MODIFY,
}

/** A form that every word of the class has ([label] is its key), or one named by the user. */
class FormFields(val label: String, name: String, value: String, reading: String) {
    var name by mutableStateOf(name)
    var value by mutableStateOf(value)
    var reading by mutableStateOf(reading)

    fun form(res: Resources) =
        WordFormValue(if (label.isEmpty()) res.formLabel(name) else label, value, reading)

    /** There is something to store, but no name for it. */
    val lacksName
        get() = label.isEmpty() && name.isBlank() && (value.isNotBlank() || reading.isNotBlank())
}

class SentenceFields(text: String, translation: String) {
    var text by mutableStateOf(text)
    var translation by mutableStateOf(translation)
}

class WordForm(
    mode: WordMode,
    val file: File,
    val language: Language,
    original: Word?,
    keepAdding: Boolean,
) : Form() {
    var mode by mutableStateOf(mode)
    /** The word that is modified. */
    var original by mutableStateOf(original)
    /** Creates another word after this one. */
    var keepAdding by mutableStateOf(keepAdding)
    /** The class and the tags of the next word, when the form changed from creating words. */
    var next: Entry? = null

    var word by mutableStateOf("")
    var reading by mutableStateOf("")
    var cls by mutableStateOf("")
    var transitivity by mutableStateOf<Transitivity?>(null)
    var group by mutableStateOf<VerbGroup?>(null)
    /** One in each line. */
    var meanings by mutableStateOf("")
    var note by mutableStateOf("")
    val tags = mutableStateListOf<String>()
    /** A tag that has not been added yet. */
    var tag by mutableStateOf("")
    /** The forms of all classes, so that nothing is lost when another class is chosen. */
    var forms by mutableStateOf(emptyList<FormFields>())
    /** Those that the user has added. */
    val more = mutableStateListOf<FormFields>()
    val sentences = mutableStateListOf<SentenceFields>()
    /** What came out of the last suggestion of forms. */
    var suggested by mutableStateOf<Txt?>(null)
    /** Whether these have been changed. Before that it is no mistake that they are empty. */
    var wordTouched by mutableStateOf(false)
    var meaningsTouched by mutableStateOf(false)
    /** Goes up when the form is filled again, so that the screen scrolls to the top. */
    var filled by mutableIntStateOf(0)
    val scroll = ScrollState(0)

    /** The classes to choose from; "" is no class. */
    val classes: List<String>
        get() {
            val all = listOf("") + language.classes
            return if (cls in all) all else all + cls
        }

    val isNew
        get() = mode != WordMode.MODIFY

    fun fill(entry: Entry, res: Resources) {
        word = singleLine(entry.word)
        reading = singleLine(entry.reading)
        cls = entry.cls
        transitivity = entry.transitivity
        group = entry.group
        meanings = entry.meanings.joinToString("\n")
        note = singleLine(entry.note)
        tags.clear()
        tags.addAll(entry.tags)
        tag = ""
        val own = language.forms(entry.cls)
        val labels = (own + language.classes.flatMap { language.forms(it) }).distinct()
        forms = labels.map { label ->
            val form = entry.form(label)?.takeIf { label in own }
            FormFields(
                label,
                "",
                singleLine(form?.value ?: ""),
                singleLine(form?.reading ?: ""),
            )
        }
        more.clear()
        for (f in entry.forms.filter { it.label !in own }) {
            more.add(
                FormFields("", res.formName(f.label), singleLine(f.value), singleLine(f.reading)),
            )
        }
        sentences.clear()
        for (s in entry.sentences) {
            sentences.add(SentenceFields(singleLine(s.text), singleLine(s.translation)))
        }
        suggested = null
        wordTouched = false
        meaningsTouched = false
        filled++
    }

    /** The forms of the chosen class. */
    fun ownForms(): List<FormFields> =
        language.forms(cls).mapNotNull { label -> forms.firstOrNull { it.label == label } }

    val hasTypes
        get() = language.hasVerbTypes(cls)

    fun entry(res: Resources): Entry {
        // A tag counts even if it has not been added.
        val tags = tags.toList() + splitTags(tag)
        return Entry(
                word = word,
                reading = reading,
                cls = cls,
                meanings = meanings.lines(),
                note = note,
                transitivity = transitivity.takeIf { hasTypes },
                group = group.takeIf { hasTypes },
                forms = (ownForms() + more).map { it.form(res) },
                sentences = sentences.map { Sentence(it.text, it.translation) },
                tags = tags,
            )
            .tidy()
    }

    val lacksName
        get() = more.any { it.lacksName }

    fun ready(entry: Entry) = entry.word.isNotEmpty() && entry.meanings.isNotEmpty() && !lacksName

    /** Another word of the book that is the same as what has been entered. */
    fun duplicate(words: List<Word>, entry: Entry): Word? {
        if (entry.word.isEmpty()) return null
        val own = original?.id.takeIf { mode == WordMode.MODIFY }
        return words.firstOrNull { it.id != own && it.entry.isSame(entry) }
    }

    fun addTag() {
        for (t in splitTags(tag)) putTag(t)
        tag = ""
    }

    fun putTag(t: String) {
        if (t !in tags) tags.add(t)
        tag = ""
    }

    /** Whether there are rules for the forms of the class. */
    val canSuggest
        get() =
            language == Language.JAPANESE &&
                when (cls) {
                    "verb" -> group != null
                    else -> cls == "i-adj" || cls == "na-adj"
                }

    /** Fills in the forms that follow from the rules, but only where there is nothing yet. */
    fun suggest(res: Resources) {
        val suggestions = suggest(entry(res))
        var count = 0
        for (s in suggestions) {
            for (f in forms.filter { it.label == s.label }) {
                if (s.value.isNotEmpty() && f.value.isBlank()) {
                    f.value = s.value
                    count++
                }
                if (s.reading.isNotEmpty() && f.reading.isBlank()) {
                    f.reading = s.reading
                    count++
                }
            }
        }
        suggested =
            txt(
                when {
                    suggestions.isEmpty() -> R.string.word_suggest_none
                    count == 0 -> R.string.word_suggest_full
                    else -> R.string.word_suggest_done
                },
            )
    }
}

/** Opens the form for a new word, a copy of the selected one, or to modify a word. */
fun AppModel.openWord(mode: WordMode, res: Resources, id: Long? = null) {
    val book = book?.takeIf { it.isReady } ?: return
    val word =
        if (mode == WordMode.CREATE) null
        else book.word(id ?: book.listPage?.selection ?: return) ?: return
    val form =
        WordForm(
            mode,
            book.file.file,
            book.language,
            word.takeIf { mode == WordMode.MODIFY },
            settings.keepAdding,
        )
    form.fill(word?.entry ?: Entry(), res)
    this.form = form
}

/** Goes on with the word that was there already, and adds what is new. */
fun AppModel.modifyDuplicate(form: WordForm, res: Resources) {
    val book = book ?: return
    val entry = form.entry(res)
    val word = form.duplicate(book.words, entry) ?: return
    form.next =
        Entry(cls = entry.cls, tags = entry.tags).takeIf {
            form.mode == WordMode.CREATE && form.keepAdding
        }
    form.mode = WordMode.MODIFY
    form.original = word
    form.fill(word.entry.absorb(entry), res)
    say(txt(R.string.word_merged))
}

fun AppModel.submit(form: WordForm, res: Resources) {
    val entry = form.entry(res)
    if (!form.ready(entry)) return
    val old = form.original.takeIf { form.mode == WordMode.MODIFY }
    val file = form.file
    start(
        form.work,
        job = { cancel, _ ->
            Database.open(file).use { db ->
                if (old != null) old.copy(entry = db.update(old.id, entry, cancel))
                else db.add(entry, cancel)
            }
        },
    ) { word ->
        saved(form, word, res)
    }
}

private fun AppModel.saved(form: WordForm, word: Word, res: Resources) {
    val text = word.entry.word
    say(
        txt(
            if (form.mode == WordMode.MODIFY) R.string.word_modified else R.string.word_created,
            "word" to text,
        ),
    )
    val creates = form.mode == WordMode.CREATE
    val next =
        if (creates && form.keepAdding) Entry(cls = word.entry.cls, tags = word.entry.tags)
        else form.next.also { form.next = null }
    if (creates && settings.keepAdding != form.keepAdding) {
        updateSettings { it.copy(keepAdding = form.keepAdding) }
    }
    changed(form.file) { book ->
        book.put(word)
        book.listPage?.let {
            it.selected = null
            it.scroll = Scroll.Reveal(word.id)
        }
    }
    if (next == null) {
        close(form)
    } else {
        form.mode = WordMode.CREATE
        form.original = null
        form.fill(next, res)
    }
}

// ---- Seeing a word ----

class ViewForm(id: Long, val ids: List<Long>, val hasLinks: Boolean) : Form() {
    var id by mutableStateOf(id)
    val scroll = ScrollState(0)

    fun beside(next: Boolean): Long? {
        val place = ids.indexOf(id)
        if (place < 0) return null
        return ids.getOrNull(if (next) place + 1 else place - 1)
    }
}

/** Shows a word of the list, or of the practice when [ids] is given. */
fun AppModel.openView(id: Long, ids: List<Long>? = null) {
    val book = book?.takeIf { it.isReady } ?: return
    val list = ids ?: book.listPage?.content?.ids ?: listOf(id)
    form = ViewForm(id, list, book.quizPage == null)
}

fun AppModel.turn(form: ViewForm, next: Boolean) {
    val id = form.beside(next) ?: return
    form.id = id
    book?.listPage?.scroll = Scroll.Reveal(id)
}

/** The tags of the card list the words with the same tag. */
fun AppModel.viewTag(form: ViewForm, tag: String) {
    close(form)
    openTag(tag)
}

fun AppModel.modifyViewed(form: ViewForm, res: Resources) {
    close(form)
    openWord(WordMode.MODIFY, res, form.id)
}

// ---- Deleting ----

class DeleteWordForm(val file: File, val word: Word) : Form()

fun AppModel.deleteWord() {
    val book = book?.takeIf { it.isReady } ?: return
    val word = book.word(book.listPage?.selection ?: return) ?: return
    form = DeleteWordForm(book.file.file, word)
}

fun AppModel.submit(form: DeleteWordForm) {
    val (file, id) = form.file to form.word.id
    start(form.work, job = { cancel, _ -> Database.open(file).use { it.delete(id, cancel) } }) {
        say(txt(R.string.word_deleted, "word" to form.word.entry.word))
        val ids = book?.listPage?.content?.ids.orEmpty()
        val place = ids.indexOf(id)
        // The word below takes its place, or the one above at the end.
        val next = ids.getOrNull(place + 1) ?: ids.getOrNull(place - 1)
        changed(file) { book ->
            book.remove(id)
            book.listPage?.let {
                it.selected = null
                if (next != null) it.scroll = Scroll.Reveal(next)
            }
        }
        close(form)
    }
}

class ClearPracticeForm(val file: File) : Form()

fun AppModel.clearPractice() {
    val book = book?.takeIf { it.isReady } ?: return
    form = ClearPracticeForm(book.file.file)
}

fun AppModel.submit(form: ClearPracticeForm) {
    val file = form.file
    start(form.work, job = { cancel, _ -> Database.open(file).use { it.clearPractice(cancel) } }) {
        say(txt(R.string.clear_done))
        changed(file) { it.clearLogs() }
        close(form)
    }
}

// ---- The kinds of questions ----

class KindsForm(val language: Language, kinds: Kinds) : Form() {
    var kinds by mutableStateOf(kinds)
    val choices = QuizKind.of(language)

    fun ready() = choices.any { kinds.has(it) }

    fun set(kind: QuizKind, on: Boolean) {
        kinds =
            when (kind) {
                QuizKind.WRITE -> kinds.copy(write = on)
                QuizKind.CHOOSE -> kinds.copy(choose = on)
                QuizKind.PAIR -> kinds.copy(pair = on)
            }
    }
}

fun AppModel.openKinds() {
    val book = book?.takeIf { it.isReady } ?: return
    form = KindsForm(book.language, settings.questions)
}

fun AppModel.submit(form: KindsForm) {
    if (!form.ready()) return
    close(form)
    // The questions of the old kinds are replaced.
    if (form.kinds != settings.questions) setKinds(form.kinds)
}

// ---- Searching ----

enum class Part {
    WORD,
    CONTENT,
    CLASS,
    TAG,
    CONDITION,
    CREATED,
}

val CONDITIONS = listOf(Condition.NEW, Condition.WEAK, Condition.DUE)

/** The first day of the range before the user changes it. */
private const val DAYS = 30L

class Option(val key: String) {
    var on by mutableStateOf(false)
}

class SearchForm(val language: Language, classes: List<String>, tags: List<String>) : Form() {
    var any by mutableStateOf(false)
    /** The conditions that are checked. */
    var used by mutableStateOf(setOf(Part.WORD))
    var word by mutableStateOf("")
    var content by mutableStateOf("")
    val classes = classes.map(::Option)
    val tags = tags.map(::Option)
    /** Most of all the user wants to repeat the weak ones. */
    var condition by mutableIntStateOf(1)
    var from by
        mutableStateOf(
            Date.today().toLocalDate()?.minusDays(DAYS)?.let { Date.of(it) } ?: Date.today(),
        )
    var to by mutableStateOf(Date.today())
    val scroll = ScrollState(0)

    /** Whoever fills in a condition also wants to use it. */
    fun use(part: Part, on: Boolean = true) {
        used = if (on) used + part else used - part
    }

    val range
        get() = (from to to).takeIf { from <= to }

    /** `null` if a condition is checked but not filled in. */
    fun search(): Search? {
        if (used.isEmpty()) return null
        var search = Search(any = any)
        val needle = { text: String -> Needle(text).takeIf { !it.isEmpty } }
        val chosen = { options: List<Option> ->
            options.filter { it.on }.map { it.key }.takeIf { it.isNotEmpty() }
        }
        for (part in used) {
            search =
                when (part) {
                    Part.WORD -> search.copy(word = needle(word) ?: return null)
                    Part.CONTENT -> search.copy(content = needle(content) ?: return null)
                    Part.CLASS -> search.copy(classes = chosen(classes) ?: return null)
                    Part.TAG -> search.copy(tags = chosen(tags) ?: return null)
                    Part.CONDITION -> search.copy(condition = CONDITIONS[condition])
                    Part.CREATED -> search.copy(created = range ?: return null)
                }
        }
        return search
    }
}

fun AppModel.openSearch() {
    val book = book?.takeIf { it.isReady } ?: return
    val language = book.language
    val words = book.inScope()
    val classes = (language.classes + "").filter { c -> words.any { it.entry.cls == c } }
    form = SearchForm(language, classes, tags(words))
}

fun AppModel.submit(form: SearchForm) {
    val search = form.search() ?: return
    val book = book ?: return
    close(form)
    val today = Date.today()
    showFound(book.inScope().filter { search.matches(it, today) }.map { it.id }.toSet())
}

// ---- Files ----

sealed interface FileMode {
    data object Create : FileMode

    class Rename(val file: DbFile) : FileMode

    class Descript(val file: DbFile) : FileMode

    class SaveAs(val info: Info, val words: List<Word>) : FileMode
}

class FileForm(val mode: FileMode, private val taken: Set<String>, name: String, descript: String) :
    Form() {
    var name by mutableStateOf(name)
    var descript by mutableStateOf(descript)
    /** Only for a new book. */
    var language by mutableStateOf(Language.ENGLISH)

    /** The name to write to, or why the input cannot be used. */
    fun fileName(): Result<String> = runCatching {
        val name = fileName(name)
        if (name.lowercase() in taken) throw VocabException.FileExists()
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
            is FileMode.SaveAs -> "" to mode.info.descript
            FileMode.Create -> "" to ""
        }
    form = FileForm(mode, taken, name, descript)
}

/** Saves everything, with the answers. */
fun AppModel.saveAs() {
    val book = book?.takeIf { it.isReady } ?: return
    openFileForm(FileMode.SaveAs(book.file.info, book.words))
}

fun AppModel.submit(form: FileForm) {
    val name = form.fileName().getOrNull()
    val descript = form.descript.trim()
    when (val mode = form.mode) {
        FileMode.Create -> {
            val info = Info(Database.VERSION, descript, form.language)
            write(form, name ?: return, info, emptyList(), false)
        }
        is FileMode.SaveAs ->
            write(form, name ?: return, mode.info.copy(descript = descript), mode.words, true)
        is FileMode.Rename ->
            start(form.work, job = { _, _ -> rename(mode.file.file, name ?: "") }) { to ->
                // The content stays the same, so it does not have to be read again.
                book
                    ?.takeIf { it.file.file == mode.file.file }
                    ?.let { it.file = it.file.copy(file = to, name = to.name) }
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
    info: Info,
    words: List<Word>,
    saving: Boolean,
) {
    val folder = paths.databases
    start(
        form.work,
        words.size,
        job = { cancel, progress ->
            folder.mkdirs()
            if (exists(folder, name)) throw VocabException.FileExists()
            create(File(folder, name), info, words, cancel, progress)
        },
    ) {
        val message =
            txt(if (saving) R.string.file_saved else R.string.file_created, "name" to name)
        // A new book is opened right away; a copy is not, like in the original.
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

// ---- Import ----

class Plan(val from: String, val words: List<Word>, val preview: Imported) {
    val isEmpty
        get() = preview.added == 0 && preview.tagged == 0
}

class ImportForm(
    val file: File,
    val language: Language,
    val to: String,
    val sources: List<DbFile>,
) : Form() {
    var source by mutableStateOf<Int?>(null)
    /** Also takes the answers of the words that are added. */
    var withLog by mutableStateOf(true)
    var plan by mutableStateOf<Plan?>(null)

    fun ready(): Boolean = plan?.let { !it.isEmpty } ?: (source != null)

    override fun stepBack(): Boolean = (plan != null).also { plan = null }
}

fun importName(res: Resources, file: DbFile): String =
    "${res.descript(file.info.descript)} (${file.name})"

fun importCounts(res: Resources, imported: Imported): String {
    var text = res.tr(R.string.import_added, "count" to count(imported.added))
    if (imported.skipped > 0)
        text += res.tr(R.string.import_skipped, "count" to count(imported.skipped))
    if (imported.tagged > 0)
        text += res.tr(R.string.import_tagged, "count" to count(imported.tagged))
    return text
}

fun AppModel.openImport(res: Resources) {
    val book = book?.takeIf { it.isReady } ?: return
    val path = book.file.file
    val language = book.language
    val sources =
        files.orEmpty().filter {
            it.file != path && it.info.access != Access.TOO_NEW && it.info.language == language
        }
    form = ImportForm(path, language, importName(res, book.file), sources)
}

fun AppModel.submit(form: ImportForm, res: Resources) {
    val plan = form.plan
    val to = form.file
    if (plan == null) {
        val source = form.sources.getOrNull(form.source ?: return) ?: return
        val name = importName(res, source)
        start(
            form.work,
            job = { cancel, _ ->
                val words = Database.open(source.file).use { it.words(cancel) }
                val preview = Database.open(to).use { it.previewImport(words, cancel) }
                Plan(name, words, preview)
            },
        ) {
            form.plan = it
        }
        return
    }
    val (language, withLog) = form.language to form.withLog
    start(
        form.work,
        plan.words.size,
        job = { cancel, progress ->
            Database.open(to).use { it.import(language, plan.words, withLog, cancel, progress) }
        },
    ) { imported ->
        say(Txt.Plain(res.tr(R.string.import_done, "counts" to importCounts(res, imported))))
        close(form)
        if (book?.file?.file == to) reloadBook()
    }
}

// ---- Replacing files ----

class OverwriteForm(val names: List<String>, val confirm: () -> Unit) : Form()
