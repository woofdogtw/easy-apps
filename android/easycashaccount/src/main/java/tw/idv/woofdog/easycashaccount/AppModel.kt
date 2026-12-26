// What is on the screen and what the commands do. The screen only draws this.
package tw.idv.woofdog.easycashaccount

import android.app.Application
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.File
import java.math.BigDecimal
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tw.idv.woofdog.easycashaccount.ledger.Access
import tw.idv.woofdog.easycashaccount.ledger.Cancel
import tw.idv.woofdog.easycashaccount.ledger.Content
import tw.idv.woofdog.easycashaccount.ledger.Database
import tw.idv.woofdog.easycashaccount.ledger.Date
import tw.idv.woofdog.easycashaccount.ledger.DbFile
import tw.idv.woofdog.easycashaccount.ledger.Kind
import tw.idv.woofdog.easycashaccount.ledger.LedgerException
import tw.idv.woofdog.easycashaccount.ledger.Share
import tw.idv.woofdog.easycashaccount.ledger.Sums
import tw.idv.woofdog.easycashaccount.ledger.Transaction
import tw.idv.woofdog.easycashaccount.ledger.byType
import tw.idv.woofdog.easycashaccount.ledger.list
import tw.idv.woofdog.easycashaccount.ledger.probe
import tw.idv.woofdog.easycashaccount.ledger.shares

const val WEBSITE = "https://woofdogtw.github.io/easy-apps/"
const val DOWNLOAD = "https://github.com/woofdogtw/easycashaccount/releases"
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
    /** The newest transaction. */
    data object End : Scroll

    /** Only as far as needed to show the transaction. */
    data class Reveal(val no: Long) : Scroll

    data class ToRow(val row: Int) : Scroll
}

sealed interface Page

/** The whole database, or the result of a search. */
class ListPage(content: Content, val found: Boolean) : Page {
    var content by mutableStateOf(content)
    /** Long-pressed for the commands that change it. */
    var selected by mutableStateOf<Long?>(null)
    /** Shows the months instead of the transactions. */
    var byMonth by mutableStateOf(false)
    val list = LazyListState()
    val months = LazyGridState()
    var scroll by mutableStateOf<Scroll?>(Scroll.End)

    val selection: Transaction?
        get() = selected?.takeIf { !byMonth }?.let { content.get(it) }
}

class StatsPage(val view: StatsView) : Page {
    var tab by mutableIntStateOf(0)
}

sealed interface StatsView {
    /** The grand total comes first, without a type. */
    class Budget(val rows: List<Pair<String?, Sums>>, val until: Date?) : StatsView

    class Total(val from: Date, val to: Date, val sums: Sums) : StatsView

    /** The tabs are [PERCENT_TABS]. */
    class Percent(val shares: List<List<Share>>) : StatsView
}

/** The order of the tabs on the percentage page. */
val PERCENT_TABS = listOf(Kind.EXPENSE, Kind.INCOME, Kind.BUDGET)

class Book(file: DbFile) {
    var file by mutableStateOf(file)
    var state by mutableStateOf<BookState>(BookState.Loading)
    var loaded by mutableIntStateOf(0)
    /** Sorted for the current language. */
    var types by mutableStateOf(emptyList<String>())
    /** The whole database at the bottom, then search results and statistics. */
    val pages = mutableStateListOf<Page>()
    /** 0 for the transactions, 1 for the types. */
    var tab by mutableIntStateOf(0)
    /** Nothing has ever been written, so there may be a database to fetch from a server. */
    var untouched by mutableStateOf(false)
    val cancel = Cancel()
    var found = 0

    val isReady
        get() = state == BookState.Ready

    val base: ListPage?
        get() = pages.firstOrNull() as? ListPage

    val top: Page?
        get() = pages.lastOrNull()

    val list: ListPage?
        get() = top as? ListPage

    /** The tabs are on the screen. */
    val hasTabs
        get() = pages.size <= 1 && (state == BookState.Loading || isReady)

    val showsTypes
        get() = tab == 1 && pages.size <= 1

    /** Why the database cannot be changed here, if it cannot. */
    fun locked(): Txt? =
        when {
            !isReady -> txt(R.string.reason_loading)
            file.info.access != Access.READ_WRITE -> txt(R.string.reason_read_only)
            pages.size > 1 -> txt(R.string.reason_found)
            else -> null
        }

    fun usage(type: String): Int = base?.content?.all?.count { it.entry.typeName == type } ?: 0
}

class AppModel(app: Application) : AndroidViewModel(app) {
    val paths = Paths(app)
    val secrets = Secrets(app)
    var settings by mutableStateOf(Settings.load(paths))
        private set

    /** The language that names are sorted for. The screen sets it. */
    var locale: Locale = Locale.getDefault()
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

    /** Puts what was made in the old language in the order of the new one. */
    fun setLocale(locale: Locale) {
        if (locale == this.locale) return
        this.locale = locale
        book?.let { it.types = sortNames(it.types, locale) }
    }

    fun sorted(names: Collection<String>): List<String> = sortNames(names.toList(), locale)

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
                            val types = db.types()
                            val list = db.transactions(book.cancel) { book.loaded = it }
                            Triple(types, list, db.info.lastModify == 0L)
                        }
                    }
                }
            // Another file may have been opened in the meantime.
            if (this@AppModel.book !== book || book.cancel.isCancelled) return@launch
            result.fold(
                { (types, list, untouched) ->
                    book.untouched = untouched
                    book.types = sorted(types)
                    book.pages.add(ListPage(Content.of(list), false))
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

    fun setRange(range: ClosedRange<Date>?) {
        val page = book?.list ?: return
        page.content = page.content.withRange(range)
        page.selected = null
        page.byMonth = false
        page.scroll = Scroll.End
    }

    fun showFound(list: List<Transaction>) {
        val book = book ?: return
        book.found++
        book.pages.add(ListPage(Content.of(list), true))
    }

    fun showStats(kind: Int) {
        val book = book ?: return
        if (book.top is StatsPage) book.pages.removeAt(book.pages.lastIndex)
        val content = book.list?.content ?: return
        val shown = content.shown
        val view =
            when (kind) {
                0 -> {
                    val rows = ArrayList<Pair<String?, Sums>>()
                    rows.add(null to content.sums)
                    val types = byType(shown).toMap()
                    for (name in sorted(types.keys)) rows.add(name to types.getValue(name))
                    val end = content.range?.endInclusive
                    StatsView.Budget(rows, end?.takeIf { it >= Date.today() })
                }
                1 ->
                    StatsView.Total(
                        shown.firstOrNull()?.entry?.date ?: return,
                        shown.last().entry.date,
                        content.sums,
                    )
                else -> StatsView.Percent(PERCENT_TABS.map { shares(shown, it) })
            }
        book.pages.add(StatsPage(view))
    }

    /** What the back key or ← does, if anything. The forms handle it by themselves. */
    fun canGoBack(): Boolean =
        panel != null ||
            expanded != null ||
            picked != null ||
            book.let {
                it != null &&
                    (it.pages.size > 1 ||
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
            book.pages.size > 1 -> book.pages.removeAt(book.pages.lastIndex)
            !wide -> closeBook()
        }
    }

    /** ← in the top bar: like the back key, but it does not end a selection. */
    fun canGoUp(): Boolean = book.let {
        it != null && (it.pages.size > 1 || it.list?.byMonth == true || !wide)
    }

    fun goUp() {
        val book = book ?: return
        book.list?.selected = null
        when {
            book.list?.byMonth == true -> book.list?.byMonth = false
            book.pages.size > 1 -> book.pages.removeAt(book.pages.lastIndex)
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
                if (it is LedgerException.Cancelled) {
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

fun BigDecimal.isNegative() = signum() < 0
