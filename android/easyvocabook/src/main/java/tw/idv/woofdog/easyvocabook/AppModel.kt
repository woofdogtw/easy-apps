// What is on the screen and what the commands do. The screen only draws this. The pages follow
// rust/apps/easyvocabook/src/ui/book.rs.
package tw.idv.woofdog.easyvocabook

import android.app.Application
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.File
import java.security.SecureRandom
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tw.idv.woofdog.easyvocabook.vocab.Access
import tw.idv.woofdog.easyvocabook.vocab.Answer
import tw.idv.woofdog.easyvocabook.vocab.Cancel
import tw.idv.woofdog.easyvocabook.vocab.Database
import tw.idv.woofdog.easyvocabook.vocab.Date
import tw.idv.woofdog.easyvocabook.vocab.DbFile
import tw.idv.woofdog.easyvocabook.vocab.Group
import tw.idv.woofdog.easyvocabook.vocab.Kinds
import tw.idv.woofdog.easyvocabook.vocab.Language
import tw.idv.woofdog.easyvocabook.vocab.Needle
import tw.idv.woofdog.easyvocabook.vocab.Question
import tw.idv.woofdog.easyvocabook.vocab.Reply
import tw.idv.woofdog.easyvocabook.vocab.Round
import tw.idv.woofdog.easyvocabook.vocab.SortBy
import tw.idv.woofdog.easyvocabook.vocab.Summary
import tw.idv.woofdog.easyvocabook.vocab.Task
import tw.idv.woofdog.easyvocabook.vocab.Transitivity
import tw.idv.woofdog.easyvocabook.vocab.Verdict
import tw.idv.woofdog.easyvocabook.vocab.VocabException
import tw.idv.woofdog.easyvocabook.vocab.Word
import tw.idv.woofdog.easyvocabook.vocab.WordClass
import tw.idv.woofdog.easyvocabook.vocab.arrange
import tw.idv.woofdog.easyvocabook.vocab.askable
import tw.idv.woofdog.easyvocabook.vocab.grade
import tw.idv.woofdog.easyvocabook.vocab.list
import tw.idv.woofdog.easyvocabook.vocab.next
import tw.idv.woofdog.easyvocabook.vocab.nextIn
import tw.idv.woofdog.easyvocabook.vocab.probe
import tw.idv.woofdog.easyvocabook.vocab.summarize
import tw.idv.woofdog.easyvocabook.vocab.weakest

const val WEBSITE = "https://woofdogtw.github.io/easy-apps/"
const val DOWNLOAD = "https://github.com/woofdogtw/easyvocabook/releases"
const val AUTHOR = "Chien-Hong Chan"
const val MAIL = "woofdogtw@hotmail.com"

/** Which command bar shows its labels. */
enum class Bar {
    FILES,
    BOOK,
}

enum class Tab {
    PRACTICE,
    WORDS,
}

sealed interface BookState {
    data object Loading : BookState

    data object Ready : BookState

    class Failed(val error: Txt) : BookState

    /** Written by a later version of this program. */
    data object TooNew : BookState
}

/** What a page is about, for its title. */
sealed interface Title {
    data object None : Title

    data class Tag(val tag: String) : Title

    data class Found(val number: Int) : Title

    data object Weakest : Title
}

/** Where a list should scroll to once it is on the screen. */
sealed interface Scroll {
    data object Top : Scroll

    /** Only as far as needed to show the word. */
    data class Reveal(val id: Long) : Scroll

    data class ToRow(val row: Int) : Scroll
}

data class Order(val by: SortBy = SortBy.WORD, val descending: Boolean = false) {
    /** The same column again turns the order around. */
    fun select(by: SortBy) = Order(by, this.by == by && !descending)
}

/** The words of one group, below its header. [row] is the row of the header. */
class Section(val group: Group, val words: List<Word>, val row: Int)

/** The rows of a list: a header for each group, and its words. */
class Content(val sections: List<Section>, val total: Int, val practiced: Int) {
    val count = sections.sumOf { it.words.size }
    val rowCount = count + sections.size
    val ids: List<Long> = sections.flatMap { s -> s.words.map { it.id } }

    fun rowOf(id: Long): Int? {
        for (s in sections) {
            val i = s.words.indexOfFirst { it.id == id }
            if (i >= 0) return s.row + 1 + i
        }
        return null
    }

    fun groupOf(row: Int): Int = maxOf(0, sections.indexOfLast { it.row <= row })

    fun rowOfGroup(group: Int): Int = sections.getOrNull(group)?.row ?: 0

    companion object {
        val EMPTY = Content(emptyList(), 0, 0)

        fun of(words: List<Word>, language: Language, order: Order, filter: Needle): Content {
            val shown = words.filter { filter.matches(it) }
            var row = 0
            val sections =
                arrange(shown, language, order.by, order.descending).map { (group, list) ->
                    Section(group, list, row).also { row += 1 + list.size }
                }
            return Content(sections, words.size, shown.count { it.log.isNotEmpty() })
        }
    }
}

/** All words of a book, or some that have been searched for. */
class ListPage(
    /** The numbers of the words that have been found. `null` for all. */
    val scope: Set<Long>?,
    val title: Title,
) {
    var order by mutableStateOf(Order())
    var filter by mutableStateOf("")
    var content by mutableStateOf(Content.EMPTY)
    /** Long-pressed for the commands that change it. */
    var selected by mutableStateOf<Long?>(null)
    /** Shows the groups instead of the words. */
    var byGroup by mutableStateOf(false)
    val list = LazyListState()
    val tiles = LazyGridState()
    var scroll by mutableStateOf<Scroll?>(null)

    val isFiltered
        get() = filter.isNotBlank()

    /** Call after the words, the order or the filter have changed. The list stays where it is. */
    fun arrange(words: List<Word>, language: Language) {
        val mine = if (scope == null) words else words.filter { it.id in scope }
        content = Content.of(mine, language, order, Needle(filter))
        selected = selected?.takeIf { content.rowOf(it) != null }
    }

    /** The selected word, unless the index hides it. */
    val selection: Long?
        get() = selected?.takeIf { !byGroup }
}

sealed interface Stage {
    data object Asking : Stage

    /** The answer is being written. Nothing is revealed before it is certain that it counts. */
    data object Saving : Stage

    class Answered(val verdict: Verdict) : Stage
}

/** The practice of all words of a book, or of some of them. */
class QuizPage(val scope: Set<Long>?, val title: Title) {
    val round = Round()
    var question by mutableStateOf<Question?>(null)
    var stage by mutableStateOf<Stage>(Stage.Asking)
    var word by mutableStateOf("")
    var form by mutableStateOf("")
    var transitivity by mutableStateOf<Transitivity?>(null)
    var chosen by mutableStateOf(emptySet<Int>())
    /** How many questions have been answered, and how many of them right. */
    var count by mutableIntStateOf(0)
    var right by mutableIntStateOf(0)
    /** How many words can be asked, and how many of them are due. */
    var ready by mutableIntStateOf(0)
    var due by mutableIntStateOf(0)
    /** Grows with each question, so that the screen puts the cursor into the first field. */
    var asked by mutableIntStateOf(0)
    val scroll = ScrollState(0)

    val isAsking
        get() = question != null && stage == Stage.Asking

    val isAnswered
        get() = stage is Stage.Answered

    val verdict
        get() = (stage as? Stage.Answered)?.verdict

    /** Nothing has been entered. A wrong answer needs something; there is a button to give up. */
    val isBlank
        get() = word.isBlank() && form.isBlank() && transitivity == null && chosen.isEmpty()

    fun reply() = Reply(word, form, transitivity, chosen)

    fun words(all: List<Word>) = if (scope == null) all else all.filter { it.id in scope }

    private fun countWords(all: List<Word>, language: Language, kinds: Kinds) {
        val today = Date.today()
        var ready = 0
        var due = 0
        for (w in words(all)) {
            if (askable(w.entry, language, kinds)) {
                ready++
                if ((nextIn(w.log, today) ?: 1) <= 0) due++
            }
        }
        this.ready = ready
        this.due = due
    }

    /** Asks another question. The current one counts as asked, answered or not. */
    fun next(all: List<Word>, language: Language, kinds: Kinds) {
        if (stage == Stage.Saving) return
        question?.let { round.note(it.id) }
        countWords(all, language, kinds)
        question = next(all, words(all), language, kinds, round, Date.today(), RANDOM)
        stage = Stage.Asking
        transitivity = null
        chosen = emptySet()
        word = ""
        form = ""
        asked++
    }

    /**
     * Call after words have changed. A question is replaced when its word is not there any more.
     */
    fun update(all: List<Word>, language: Language, kinds: Kinds) {
        val id = question?.id
        if (id != null && all.any { it.id == id }) {
            countWords(all, language, kinds)
        } else {
            stage = Stage.Asking
            next(all, language, kinds)
        }
    }

    /**
     * Drops the question, because its word is not the same any more. `null` for whatever word it is
     * about. The one with this number keeps its question if the answer has been given.
     */
    fun forget(id: Long?) {
        val q = question ?: return
        if (id == null || (q.id == id && !isAnswered)) {
            round.note(q.id)
            question = null
            stage = Stage.Asking
        }
    }

    /** What to tell when the page is left. */
    fun result(): Txt? =
        if (count > 0) {
            txt(R.string.quiz_result, "count" to count(count), "right" to count(right))
        } else null

    companion object {
        private val generator = SecureRandom()
        val RANDOM = { generator.nextDouble() }
    }
}

/** The statistics of the words of a page. */
class StatsPage(val scope: Set<Long>?, val title: Title) {
    var all by mutableStateOf(Summary())
    var classes by mutableStateOf(emptyList<Pair<WordClass, Summary>>())
    var weakest by mutableStateOf(emptyList<Pair<Word, Double>>())

    fun update(words: List<Word>, language: Language) {
        val mine = if (scope == null) words else words.filter { it.id in scope }
        val (all, classes) = summarize(mine, language, Date.today())
        this.all = all
        this.classes = classes
        weakest = weakest(mine)
    }
}

/** A page that covers the tabs. */
sealed interface Page {
    class Found(val page: ListPage) : Page

    class Quiz(val page: QuizPage) : Page

    class Stats(val page: StatsPage) : Page
}

class Book(file: DbFile) {
    var file by mutableStateOf(file)
    var state by mutableStateOf<BookState>(BookState.Loading)
    var loaded by mutableIntStateOf(0)
    /** Sorted by number. Empty until the file has been read. */
    var words by mutableStateOf(emptyList<Word>())
    var tab by mutableStateOf(Tab.PRACTICE)
    val list = ListPage(null, Title.None)
    val quiz = QuizPage(null, Title.None)
    /** The last one is on the screen. */
    var pages by mutableStateOf(emptyList<Page>())
    /** Nothing has ever been written, so there may be a book to fetch from a server. */
    var untouched by mutableStateOf(false)
    /** How often something has been searched for. */
    var searches = 0
    val cancel = Cancel()

    val isReady
        get() = state == BookState.Ready

    val language: Language
        get() = file.info.language

    fun word(id: Long): Word? {
        val i = words.binarySearchBy(id) { it.id }
        return if (i >= 0) words[i] else null
    }

    /** The list on the screen, if there is one. */
    val listPage: ListPage?
        get() {
            if (!isReady) return null
            return when (val top = pages.lastOrNull()) {
                is Page.Found -> top.page
                null -> if (tab == Tab.WORDS) list else null
                else -> null
            }
        }

    /** The practice on the screen, if there is one. */
    val quizPage: QuizPage?
        get() {
            if (!isReady) return null
            return when (val top = pages.lastOrNull()) {
                is Page.Quiz -> top.page
                null -> if (tab == Tab.PRACTICE) quiz else null
                else -> null
            }
        }

    val statsPage: StatsPage?
        get() = (pages.lastOrNull() as? Page.Stats)?.page

    fun quizzes(): List<QuizPage> = pages.mapNotNull { (it as? Page.Quiz)?.page } + quiz

    /** The numbers of the words that the page on the screen is about. `null` for all. */
    val scope: Set<Long>?
        get() = listPage?.scope ?: quizPage?.scope ?: statsPage?.scope

    /** The words of [scope]. */
    fun inScope(): List<Word> {
        val scope = scope ?: return words
        return words.filter { it.id in scope }
    }

    /** Why nothing can be changed now. */
    fun locked(): Txt? = if (!isReady) txt(R.string.reason_loading) else null

    /** Adds a word, or replaces the one with the same number. */
    fun put(word: Word) {
        val list = words.toMutableList()
        val i = list.binarySearchBy(word.id) { it.id }
        if (i >= 0) list[i] = word else list.add(-i - 1, word)
        words = list
        quizzes().forEach { it.forget(word.id) }
    }

    fun remove(id: Long) {
        words = words.filter { it.id != id }
    }

    fun addAnswers(id: Long, answers: List<Answer>) {
        untouched = false
        val i = words.binarySearchBy(id) { it.id }
        if (i < 0) return
        val word = words[i]
        // The file may have been read again since.
        val last = word.log.lastOrNull()?.time
        val added = answers.filter { last == null || it.time > last }
        val list = words.toMutableList()
        list[i] = word.copy(log = word.log + added)
        words = list
    }

    fun clearLogs() {
        words = words.map { it.copy(log = emptyList()) }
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
    /** Set by the screen: there is room for the files beside the book. */
    var wide = false

    private val _messages = MutableSharedFlow<Txt>(extraBufferCapacity = 16)
    val messages: SharedFlow<Txt> = _messages

    init {
        registerClients(app)
        reloadFiles()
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

    // ---- The open book ----

    fun openFile(file: DbFile) {
        val open = book
        if (open != null && open.file.file == file.file && open.state !is BookState.Failed) return
        loadBook(Book(file), true)
    }

    /** Reads the open book again, for example after an import. Its tabs stay as they are. */
    fun reloadBook() {
        val old = book ?: return
        val book = Book(old.file)
        book.tab = old.tab
        loadBook(book, false)
    }

    /** Another file has taken the place of this one, for example the one of a server. */
    fun fileReplaced(file: File) {
        val open = book
        if (open != null && open.file.file == file) {
            val info = runCatching { probe(file) }.getOrNull()
            if (info != null) open.file = open.file.copy(info = info)
            reloadBook()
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

    /** [isNew] selects the tab to start with. */
    private fun loadBook(book: Book, isNew: Boolean) {
        this.book?.cancel?.cancel()
        this.book = book
        if (book.file.info.access == Access.TOO_NEW) {
            book.state = BookState.TooNew
            return
        }
        viewModelScope.launch {
            val result =
                withContext(Dispatchers.IO) {
                    runCatching {
                        Database.open(book.file.file).use { db ->
                            val words = db.words(book.cancel) { book.loaded = it }
                            words to (db.info.lastModify == 0L)
                        }
                    }
                }
            // Another file may have been opened in the meantime.
            if (this@AppModel.book !== book || book.cancel.isCancelled) return@launch
            result.fold(
                { (words, untouched) ->
                    if (isNew && words.isEmpty()) book.tab = Tab.WORDS
                    book.words = words
                    book.untouched = untouched
                    book.state = BookState.Ready
                    refresh()
                },
                { book.state = BookState.Failed(errorTxt(it)) },
            )
        }
    }

    fun closeBook() {
        book?.let { leave(it) }
        book?.cancel?.cancel()
        book = null
    }

    /** Applies a change that has been written to the book to what is on the screen. */
    fun changed(file: File, change: (Book) -> Unit) {
        val book = book?.takeIf { it.file.file == file } ?: return
        book.untouched = false
        change(book)
        refresh()
    }

    /** Brings the page on the screen up to date. Call after words have changed. */
    fun refresh() {
        val book = book?.takeIf { it.isReady } ?: return
        val language = book.language
        book.listPage?.arrange(book.words, language)
        book.quizPage?.update(book.words, language, settings.questions)
        book.statsPage?.update(book.words, language)
    }

    fun showTab(tab: Tab) {
        val book = book ?: return
        if (book.tab == tab) return
        // The tab that is left keeps no selection and no index.
        book.list.selected = null
        book.list.byGroup = false
        book.tab = tab
        refresh()
    }

    private fun push(page: Page) {
        val book = book ?: return
        book.list.selected = null
        book.listPage?.selected = null
        book.pages = book.pages + page
        refresh()
    }

    /** Tells the result of a practice that is left. */
    private fun leave(book: Book) {
        for (page in book.pages) (page as? Page.Quiz)?.page?.result()?.let(::say)
        book.quiz.result()?.let(::say)
    }

    private fun pop() {
        val book = book ?: return
        val top = book.pages.lastOrNull() ?: return
        (top as? Page.Quiz)?.page?.result()?.let(::say)
        book.pages = book.pages.dropLast(1)
        refresh()
    }

    // ---- The list ----

    fun select(id: Long?) {
        book?.listPage?.selected = id
    }

    fun setFilter(text: String) {
        val book = book ?: return
        val page = book.listPage ?: return
        page.filter = text
        page.arrange(book.words, book.language)
        page.scroll = Scroll.Top
    }

    fun sortBy(by: SortBy) {
        val book = book ?: return
        val page = book.listPage ?: return
        page.order = page.order.select(by)
        page.arrange(book.words, book.language)
        page.byGroup = false
        page.scroll = Scroll.Top
    }

    fun showIndex(on: Boolean) {
        val page = book?.listPage ?: return
        if (on) {
            val group = page.content.groupOf(page.list.firstVisibleItemIndex)
            page.byGroup = true
            viewModelScope.launch { page.tiles.scrollToItem(group) }
        } else {
            page.byGroup = false
        }
    }

    fun goToGroup(group: Int) {
        val page = book?.listPage ?: return
        page.byGroup = false
        page.scroll = Scroll.ToRow(page.content.rowOfGroup(group))
    }

    /** Lists the words with this tag. */
    fun openTag(tag: String) {
        val book = book ?: return
        val ids = book.words.filter { tag in it.entry.tags }.map { it.id }.toSet()
        push(Page.Found(ListPage(ids, Title.Tag(tag))))
    }

    fun showFound(ids: Set<Long>) {
        val book = book ?: return
        book.searches++
        push(Page.Found(ListPage(ids, Title.Found(book.searches))))
    }

    /** Practices the words of the page on the screen. */
    fun practiceThese() {
        val book = book ?: return
        val page = book.listPage ?: return
        push(Page.Quiz(QuizPage(page.content.ids.toSet(), page.title)))
    }

    // ---- Statistics ----

    fun showStats() {
        val book = book ?: return
        val title = book.listPage?.title ?: book.quizPage?.title ?: Title.None
        push(Page.Stats(StatsPage(book.scope, title)))
    }

    fun practiceWeakest() {
        val page = book?.statsPage ?: return
        val ids = page.weakest.map { it.first.id }.toSet()
        if (ids.isNotEmpty()) push(Page.Quiz(QuizPage(ids, Title.Weakest)))
    }

    // ---- The practice ----

    fun nextQuestion() {
        val book = book ?: return
        book.quizPage?.next(book.words, book.language, settings.questions)
    }

    /** Grades the answer and writes it. [givesUp] shows the answer and counts as wrong. */
    fun answer(givesUp: Boolean) {
        val book = book ?: return
        val page = book.quizPage ?: return
        val question = page.question?.takeIf { page.isAsking } ?: return
        if (!givesUp && page.isBlank) return
        val word = book.word(question.id) ?: return
        val verdict = grade(book.words, word, question.task, if (givesUp) null else page.reply())
        page.stage = Stage.Saving
        val file = book.file.file
        viewModelScope.launch {
            val result =
                withContext(Dispatchers.IO) {
                    runCatching {
                        Database.open(file).use { it.record(word.id, verdict.items, Cancel()) }
                    }
                }
            result.exceptionOrNull()?.let {
                say(txt(R.string.quiz_not_saved, "error" to errorTxt(it)))
            }
            if (this@AppModel.book !== book) return@launch
            result.getOrNull()?.let { book.addAnswers(word.id, it) }
            if (page.stage == Stage.Saving) {
                if (result.isSuccess) {
                    page.count++
                    if (verdict.isRight) page.right++
                    page.stage = Stage.Answered(verdict)
                } else {
                    page.stage = Stage.Asking
                }
            }
        }
    }

    fun chooseOption(option: Int) {
        val page = book?.quizPage?.takeIf { it.isAsking } ?: return
        val options = (page.question?.task as? Task.Choose)?.options ?: return
        if (option !in options.indices) return
        page.chosen = if (option in page.chosen) page.chosen - option else page.chosen + option
    }

    fun setType(transitivity: Transitivity) {
        val page = book?.quizPage?.takeIf { it.isAsking } ?: return
        page.transitivity = transitivity
    }

    fun setKinds(kinds: Kinds) {
        updateSettings { it.copy(questions = kinds) }
        val book = book ?: return
        // The questions of the old kinds are not wanted any more.
        for (page in book.quizzes()) if (!page.isAnswered) page.forget(null)
        refresh()
    }

    // ---- Going back ----

    /** What the back key or ← does, if anything. The forms handle it by themselves. */
    fun canGoBack(): Boolean =
        panel != null ||
            expanded != null ||
            picked != null ||
            book.let {
                it != null &&
                    (it.pages.isNotEmpty() ||
                        it.listPage?.selected != null ||
                        it.listPage?.byGroup == true ||
                        !wide)
            }

    fun goBack() {
        val book = book
        val list = book?.listPage
        when {
            panel == Panel.LICENSES -> panel = Panel.ABOUT
            panel != null -> panel = null
            expanded != null -> expanded = null
            picked != null -> picked = null
            book == null -> {}
            list?.selected != null -> list.selected = null
            list?.byGroup == true -> list.byGroup = false
            book.pages.isNotEmpty() -> pop()
            !wide -> closeBook()
        }
    }

    /** ← in the top bar: like the back key, but it does not end a selection. */
    fun canGoUp(): Boolean = book.let {
        it != null && (it.pages.isNotEmpty() || it.listPage?.byGroup == true || !wide)
    }

    fun goUp() {
        val book = book ?: return
        val list = book.listPage
        list?.selected = null
        when {
            list?.byGroup == true -> list.byGroup = false
            book.pages.isNotEmpty() -> pop()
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
                if (it is VocabException.Cancelled) {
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
