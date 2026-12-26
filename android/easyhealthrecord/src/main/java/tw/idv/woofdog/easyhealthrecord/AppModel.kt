// What is on the screen and what the commands do. The screen only draws this.
package tw.idv.woofdog.easyhealthrecord

import android.app.Application
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tw.idv.woofdog.easyhealthrecord.health.Access
import tw.idv.woofdog.easyhealthrecord.health.Cancel
import tw.idv.woofdog.easyhealthrecord.health.Content
import tw.idv.woofdog.easyhealthrecord.health.Database
import tw.idv.woofdog.easyhealthrecord.health.Date
import tw.idv.woofdog.easyhealthrecord.health.DbFile
import tw.idv.woofdog.easyhealthrecord.health.HealthException
import tw.idv.woofdog.easyhealthrecord.health.Kind
import tw.idv.woofdog.easyhealthrecord.health.Moment
import tw.idv.woofdog.easyhealthrecord.health.Record
import tw.idv.woofdog.easyhealthrecord.health.Summary
import tw.idv.woofdog.easyhealthrecord.health.list
import tw.idv.woofdog.easyhealthrecord.health.probe
import tw.idv.woofdog.easyhealthrecord.health.summaries

const val WEBSITE = "https://woofdogtw.github.io/easy-apps/"
const val DOWNLOAD = "https://github.com/woofdogtw/easyhealthrecord/releases"
const val AUTHOR = "Chien-Hong Chan"
const val MAIL = "woofdogtw@hotmail.com"

/** Which command bar shows its labels. */
enum class Bar {
    FILES,
    BOOK,
}

sealed interface BookState {
    data object Loading : BookState

    data object Ready : BookState

    class Failed(val error: Txt) : BookState

    /** Written by a later version of this program. */
    data object TooNew : BookState
}

/** Where a list should scroll to once it is on the screen. */
sealed interface Scroll {
    /** The newest record. */
    data object End : Scroll

    /** Only as far as needed to show the record. */
    data class Reveal(val id: Long) : Scroll

    data class ToRow(val row: Int) : Scroll
}

/** The records of one kind. Each tab keeps its own position. */
class ListPage(val kind: Kind, content: Content) {
    var content by mutableStateOf(content)
    /** Long-pressed for the commands that change it. */
    var selected by mutableStateOf<Long?>(null)
    /** Shows the months instead of the records. */
    var byMonth by mutableStateOf(false)
    val list = LazyListState()
    val months = LazyGridState()
    var scroll by mutableStateOf<Scroll?>(Scroll.End)

    val selection: Record?
        get() = selected?.takeIf { !byMonth }?.let { content.get(it) }
}

/** The lowest, highest and average values of the records in the display range, and a chart. */
class StatsPage(
    val kind: Kind,
    val from: Date,
    val to: Date,
    val count: Int,
    val summaries: List<Summary>,
) {
    /** The row whose values the chart shows. */
    var row by mutableIntStateOf(0)
    /** The point that was tapped in the chart. */
    var point by mutableStateOf<Moment?>(null)
}

class Book(file: DbFile) {
    var file by mutableStateOf(file)
    var state by mutableStateOf<BookState>(BookState.Loading)
    var loaded by mutableIntStateOf(0)
    /** One for each of [KINDS]. Empty until the file has been read. */
    var pages by mutableStateOf(emptyList<ListPage>())
    /** The index of the kind on the screen; every database opens with the weight. */
    var tab by mutableIntStateOf(0)
    /** The statistics cover the list. */
    var stats by mutableStateOf<StatsPage?>(null)
    /** Nothing has ever been written, so there may be a database to fetch from a server. */
    var untouched by mutableStateOf(false)
    val cancel = Cancel()

    val isReady
        get() = state == BookState.Ready

    val kind: Kind
        get() = KINDS[tab]

    /** The list on the screen, unless the statistics cover it. */
    val list: ListPage?
        get() = if (stats == null) pages.getOrNull(tab) else null

    fun page(kind: Kind): ListPage? = pages.getOrNull(KINDS.indexOf(kind))

    /** Why the database cannot be changed here, if it cannot. */
    fun locked(): Txt? =
        when {
            !isReady -> txt(R.string.reason_loading)
            file.info.access != Access.READ_WRITE -> txt(R.string.reason_read_only)
            else -> null
        }
}

class AppModel(app: Application) : AndroidViewModel(app) {
    val paths = Paths(app)
    val secrets = Secrets(app)
    var settings by mutableStateOf(Settings.load(paths))
        private set

    /** `null` until everything has been read for the first time. */
    var files by mutableStateOf<List<DbFile>?>(null)
        private set

    var filesDone by mutableIntStateOf(0)
    var filesTotal by mutableIntStateOf(0)
    /** The files picked while several can be selected. */
    var picked by mutableStateOf<Set<File>?>(null)
    var book by mutableStateOf<Book?>(null)
        private set

    /** The form or question in front of everything. */
    var form by mutableStateOf<Form?>(null)
    var panel by mutableStateOf<Panel?>(null)
    var expanded by mutableStateOf<Bar?>(null)
    /** A file screen of the system to open. */
    var request by mutableStateOf<Request?>(null)
    /** The request whose file screen is open. */
    var pending: Request? = null
    /** The settings in the panel, while it is open. */
    var options: Options? = null
    /** The login page of a service, to open in the browser. */
    var loginPage by mutableStateOf<String?>(null)
    /** A page for the browser to open. */
    var openUrl by mutableStateOf<String?>(null)
    /** Set by the screen: there is room for the files beside the database. */
    var wide = false

    private val _messages = MutableSharedFlow<Txt>(extraBufferCapacity = 16)
    val messages: SharedFlow<Txt> = _messages

    init {
        registerClients(app)
        reloadFiles()
        migrateSync()
    }

    fun say(message: Txt) {
        _messages.tryEmit(message)
    }

    fun updateSettings(change: (Settings) -> Settings) {
        settings = change(settings)
        try {
            settings.save(paths)
        } catch (e: Exception) {
            say(txt(R.string.error_settings, "error" to (e.message ?: e.toString())))
        }
    }

    // ---- Files ----

    /** Reads the folder again. [select] is opened afterwards. */
    fun reloadFiles(select: File? = null) {
        viewModelScope.launch {
            val listing =
                withContext(Dispatchers.IO) {
                    runCatching {
                        list(paths.databases) { done, total ->
                            filesDone = done
                            filesTotal = total
                        }
                    }
                }
            val rows =
                listing.fold(
                    {
                        for ((name, error) in it.failed) {
                            say(
                                txt(
                                    R.string.files_failed,
                                    "name" to name,
                                    "error" to errorTxt(error),
                                ),
                            )
                        }
                        it.files
                    },
                    {
                        say(txt(R.string.files_list_failed, "error" to errorTxt(it)))
                        emptyList()
                    },
                )
            showFiles(rows, select)
        }
    }

    private fun showFiles(rows: List<DbFile>, select: File?) {
        files = rows
        picked = picked?.filter { p -> rows.any { it.file == p } }?.toSet()
        val open = book?.file?.file
        when {
            select != null -> rows.firstOrNull { it.file == select }?.let { openFile(it) }
            open != null -> {
                val file = rows.firstOrNull { it.file == open }
                if (file == null) closeBook() else refreshBookFile(file)
            }
        }
    }

    /** The files that a command applies to. */
    fun pickedFiles(): List<DbFile> {
        val picked = picked ?: return emptyList()
        return files.orEmpty().filter { it.file in picked }
    }

    fun pickFiles(on: Boolean) {
        picked = if (on) emptySet() else null
    }

    fun tapFile(file: DbFile) {
        val picked = picked
        if (picked == null) {
            openFile(file)
        } else {
            this.picked = if (file.file in picked) picked - file.file else picked + file.file
        }
    }

    fun holdFile(file: DbFile) {
        val picked = picked
        this.picked = if (picked == null) setOf(file.file) else picked + file.file
    }

    // ---- The open database ----

    fun openFile(file: DbFile) {
        val open = book
        if (open != null && open.file.file == file.file && open.state !is BookState.Failed) return
        loadBook(file)
    }

    /** Reads the open database again, for example after an import. */
    fun reloadBook() {
        book?.let { loadBook(it.file) }
    }

    /** Another file has taken the place of this one, for example the one of a server. */
    fun fileReplaced(file: File) {
        val open = book
        if (open != null && open.file.file == file) {
            val info = runCatching { probe(file) }.getOrNull()
            loadBook(if (info != null) open.file.copy(info = info) else open.file)
        }
        reloadFiles()
    }

    /** The description or the name has changed. */
    private fun refreshBookFile(file: DbFile) {
        book?.let {
            it.untouched = it.untouched && file.info.lastModify == 0L
            it.file = file
        }
    }

    private fun loadBook(file: DbFile) {
        book?.cancel?.cancel()
        val book = Book(file)
        this.book = book
        if (file.info.access == Access.TOO_NEW) {
            book.state = BookState.TooNew
            return
        }
        viewModelScope.launch {
            val result =
                withContext(Dispatchers.IO) {
                    runCatching {
                        Database.open(file.file).use { db ->
                            val all = db.all(book.cancel) { book.loaded = it }
                            all to (db.info.lastModify == 0L)
                        }
                    }
                }
            // Another file may have been opened in the meantime.
            if (this@AppModel.book !== book || book.cancel.isCancelled) return@launch
            result.fold(
                { (all, untouched) ->
                    book.untouched = untouched
                    book.pages = KINDS.map { ListPage(it, Content.of(all[it])) }
                    book.state = BookState.Ready
                },
                { book.state = BookState.Failed(errorTxt(it)) },
            )
        }
    }

    fun closeBook() {
        book?.cancel?.cancel()
        book = null
    }

    /** Applies a change that has been written to the database to what is on the screen. */
    fun changed(file: File, change: (Book) -> Unit) {
        val book = book?.takeIf { it.file.file == file } ?: return
        book.untouched = false
        change(book)
    }

    fun select(no: Long?) {
        book?.list?.selected = no
    }

    fun showMonths(on: Boolean) {
        val page = book?.list ?: return
        if (on) {
            val first = page.list.firstVisibleItemIndex
            page.byMonth = true
            viewModelScope.launch { page.months.scrollToItem(monthCell(page, first)) }
        } else {
            page.byMonth = false
        }
    }

    /** The position of a month in the grid, which has a header for each year. */
    private fun monthCell(page: ListPage, row: Int): Int {
        val months = page.content.months
        if (months.isEmpty()) return 0
        val month = minOf(page.content.monthOf(row), months.lastIndex)
        val years = months.subList(0, month + 1).map { it.yearMonth / 100 }.distinct().size
        return month + years
    }

    fun goToMonth(month: Int) {
        val page = book?.list ?: return
        page.byMonth = false
        page.scroll = Scroll.ToRow(page.content.rowOfMonth(month))
    }

    /** The range applies to all kinds. */
    fun setRange(range: ClosedRange<Date>?) {
        for (page in book?.pages.orEmpty()) {
            page.content = page.content.withRange(range)
            page.selected = null
            page.byMonth = false
            page.scroll = Scroll.End
        }
    }

    fun showStats() {
        val book = book ?: return
        val page = book.list ?: return
        val shown = page.content.shown
        if (shown.isEmpty()) return
        val range = page.content.range
        book.stats =
            StatsPage(
                page.kind,
                range?.start ?: shown.first().entry.time.date,
                range?.endInclusive ?: shown.last().entry.time.date,
                shown.size,
                summaries(page.kind, shown),
            )
    }

    /** What the back key or ← does, if anything. The forms handle it by themselves. */
    fun canGoBack(): Boolean =
        panel != null ||
            expanded != null ||
            picked != null ||
            book.let {
                it != null &&
                    (it.stats != null ||
                        it.list?.selected != null ||
                        it.list?.byMonth == true ||
                        !wide)
            }

    fun goBack() {
        val book = book
        when {
            panel == Panel.LICENSES -> panel = Panel.ABOUT
            panel != null -> panel = null
            expanded != null -> expanded = null
            picked != null -> picked = null
            book == null -> {}
            book.list?.selected != null -> book.list?.selected = null
            book.list?.byMonth == true -> book.list?.byMonth = false
            book.stats != null -> book.stats = null
            !wide -> closeBook()
        }
    }

    /** ← in the top bar: like the back key, but it does not end a selection. */
    fun canGoUp(): Boolean = book.let {
        it != null && (it.stats != null || it.list?.byMonth == true || !wide)
    }

    fun goUp() {
        val book = book ?: return
        book.list?.selected = null
        when {
            book.list?.byMonth == true -> book.list?.byMonth = false
            book.stats != null -> book.stats = null
            !wide -> closeBook()
        }
    }

    /** Runs [job] in the background for [work], and hands its result to [done]. */
    fun <T> start(
        work: Work,
        total: Int = 0,
        job: (Cancel, (Int) -> Unit) -> T,
        done: (T) -> Unit,
    ) {
        val cancel = work.begin(total)
        viewModelScope.launch {
            val result =
                withContext(Dispatchers.IO) { runCatching { job(cancel) { work.done = it } } }
            work.end()
            result.fold(done) {
                if (it is HealthException.Cancelled) {
                    if (form?.work === work) form = null
                    say(txt(R.string.work_cancelled))
                } else {
                    work.error = errorTxt(it)
                }
            }
        }
    }

    /** Runs [job] in the background without a form; errors become messages. */
    fun <T> background(job: () -> T, done: (T) -> Unit) {
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) { runCatching(job) }
            result.fold(done) { say(errorTxt(it)) }
        }
    }

    override fun onCleared() {
        book?.cancel?.cancel()
    }
}

/** The work of a form: while it runs the fields are locked, but it can be cancelled. */
class Work {
    var running by mutableStateOf(false)
        private set

    var stopping by mutableStateOf(false)
        private set

    var error by mutableStateOf<Txt?>(null)
    var done by mutableIntStateOf(0)
    /** 0 when the work is too short to show its progress. */
    var total by mutableIntStateOf(0)
        private set

    private var cancel: Cancel? = null

    fun begin(total: Int): Cancel {
        val cancel = Cancel()
        this.cancel = cancel
        this.total = total
        done = 0
        error = null
        running = true
        stopping = false
        return cancel
    }

    fun end() {
        running = false
        stopping = false
        cancel = null
    }

    fun stop() {
        cancel?.cancel()
        stopping = true
    }
}

/** The panels on the right. */
enum class Panel {
    SYNC,
    LOOK,
    ABOUT,
    LICENSES,
}
