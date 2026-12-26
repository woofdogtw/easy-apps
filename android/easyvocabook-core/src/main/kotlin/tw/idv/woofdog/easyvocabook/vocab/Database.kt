// The SQLite database; see `doc/easyvocabook/schema.md` for the format.
//
// A `Database` is open only for the duration of one operation. Files are therefore not locked by
// this program when they are renamed, backed up or replaced by synchronization.
package tw.idv.woofdog.easyvocabook.vocab

import androidx.sqlite.SQLITE_DATA_INTEGER
import androidx.sqlite.SQLITE_DATA_NULL
import androidx.sqlite.SQLITE_DATA_TEXT
import androidx.sqlite.SQLiteConnection
import androidx.sqlite.SQLiteException
import androidx.sqlite.SQLiteStatement
import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import androidx.sqlite.driver.bundled.SQLITE_OPEN_FULLMUTEX
import androidx.sqlite.driver.bundled.SQLITE_OPEN_READWRITE
import androidx.sqlite.execSQL
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.nio.file.Files

private const val NAME = "Easy Vocabulary Book"

/** How long to wait for a file that another connection has locked. */
private const val BUSY_TIMEOUT_MS = 5000L

/** Progress is reported and cancellation checked once per this many rows. */
private const val STEP = 1000

private val SCHEMA =
    listOf(
        """CREATE TABLE db_info (
        name TEXT NOT NULL,
        version INTEGER NOT NULL,
        descript TEXT NOT NULL,
        language TEXT NOT NULL,
        last_modify INTEGER NOT NULL,
        words_modify INTEGER NOT NULL,
        practice_clear INTEGER NOT NULL)""",
        """CREATE TABLE words (
        id INTEGER PRIMARY KEY,
        word TEXT NOT NULL,
        reading TEXT NOT NULL,
        pos TEXT NOT NULL,
        meaning TEXT NOT NULL,
        note TEXT NOT NULL,
        transitivity TEXT NOT NULL,
        verb_group TEXT NOT NULL,
        created INTEGER NOT NULL,
        modified INTEGER NOT NULL)""",
        """CREATE TABLE word_forms (
        word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL,
        label TEXT NOT NULL,
        value TEXT NOT NULL,
        reading TEXT NOT NULL,
        PRIMARY KEY(word_id, seq))""",
        """CREATE TABLE sentences (
        word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL,
        sentence TEXT NOT NULL,
        translation TEXT NOT NULL,
        PRIMARY KEY(word_id, seq))""",
        """CREATE TABLE tags (
        word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        PRIMARY KEY(word_id, name))""",
        """CREATE TABLE practice (
        word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
        time INTEGER NOT NULL,
        item TEXT NOT NULL,
        result INTEGER NOT NULL,
        PRIMARY KEY(word_id, time, item)) WITHOUT ROWID""",
    )

// Primary result codes of SQLite.
internal const val SQLITE_ERROR = 1
internal const val SQLITE_BUSY = 5
internal const val SQLITE_NOTADB = 26

enum class Access {
    READ_WRITE,

    /** A format newer than this program. All it can do is ask the user to update. */
    TOO_NEW,
}

data class Info(
    val version: Long,
    val descript: String,
    val language: Language,
    /** Unix time of the last change of any kind. */
    val lastModify: Long = 0,
    /** Unix time of the last change that was not practice. */
    val wordsModify: Long = 0,
    /** Older answers are not taken from other devices. 0 if the log was never cleared. */
    val practiceClear: Moment = Moment(0),
) {
    val access
        get() = if (version > Database.VERSION) Access.TOO_NEW else Access.READ_WRITE

    companion object {
        /** Of a new book. */
        fun of(language: Language, descript: String) =
            Info(Database.VERSION, descript.trim(), language)
    }
}

/** What an import has done or would do. */
data class Imported(
    val added: Int = 0,
    /** Words that were there already. */
    val skipped: Int = 0,
    /** Those of them that got more tags. */
    val tagged: Int = 0,
)

private val driver by lazy { BundledSQLiteDriver() }

private val codePattern = Regex("""Error code: (\d+)""")

/** The primary result code of an error from SQLite. */
internal fun SQLiteException.code(): Int =
    codePattern.find(message ?: "")?.groupValues?.get(1)?.toInt()?.and(0xff) ?: SQLITE_ERROR

/** Turns errors of SQLite and I/O into [VocabException]. */
internal inline fun <T> vocab(block: () -> T): T =
    try {
        block()
    } catch (e: SQLiteException) {
        throw VocabException.Sqlite(e.code(), e)
    } catch (e: IOException) {
        throw VocabException.Io(e)
    }

/**
 * No `CREATE`: a missing file is an error. Opening for writing does not change the file, but lets
 * SQLite roll back a write that was cut off by a crash.
 */
internal fun connect(file: File): SQLiteConnection {
    val conn = driver.open(file.path, SQLITE_OPEN_READWRITE or SQLITE_OPEN_FULLMUTEX)
    try {
        conn.execSQL("PRAGMA busy_timeout = $BUSY_TIMEOUT_MS")
        // Not stored in the file. Without it, deleting a word would leave the rest of it behind.
        conn.execSQL("PRAGMA foreign_keys = ON")
    } catch (e: Throwable) {
        conn.close()
        throw e
    }
    return conn
}

internal inline fun <T> SQLiteConnection.query(
    sql: String,
    vararg args: Any?,
    block: (SQLiteStatement) -> T,
): T =
    prepare(sql).use { st ->
        st.bindAll(args)
        block(st)
    }

internal fun SQLiteStatement.bindAll(args: Array<out Any?>) {
    args.forEachIndexed { i, value ->
        when (value) {
            null -> bindNull(i + 1)
            is Long -> bindLong(i + 1, value)
            is Int -> bindLong(i + 1, value.toLong())
            is Boolean -> bindLong(i + 1, if (value) 1 else 0)
            is String -> bindText(i + 1, value)
            else -> error("unsupported value $value")
        }
    }
}

/** Runs a statement and returns how many rows it changed. */
internal fun SQLiteConnection.execute(sql: String, vararg args: Any?): Int {
    query(sql, *args) { it.step() }
    return query("SELECT changes()") {
        it.step()
        it.getLong(0).toInt()
    }
}

internal fun SQLiteConnection.long(sql: String, vararg args: Any?): Long =
    query(sql, *args) {
        it.step()
        it.getLong(0)
    }

private fun SQLiteConnection.totalChanges(): Long = long("SELECT total_changes()")

/** Text that is not valid UTF-8 is read as well as possible. */
private fun SQLiteStatement.text(index: Int): String =
    when (getColumnType(index)) {
        SQLITE_DATA_NULL -> ""
        SQLITE_DATA_TEXT -> getText(index)
        else -> getBlob(index).toString(Charsets.UTF_8)
    }

private fun SQLiteStatement.integer(index: Int): Long? =
    if (getColumnType(index) == SQLITE_DATA_INTEGER) getLong(index) else null

/** Reads the basic data of a file. `null` when it is not a database of this program. */
fun probe(file: File): Info? = vocab {
    try {
        connect(file).use { readInfo(it) }
    } catch (e: SQLiteException) {
        if (e.code() == SQLITE_NOTADB) null else throw e
    }
}

private fun readInfo(conn: SQLiteConnection): Info? {
    val version =
        try {
            conn.query("SELECT name, version FROM db_info LIMIT 1") { st ->
                if (!st.step()) return null
                val name = st.getColumnType(0) == SQLITE_DATA_TEXT && st.getText(0) == NAME
                if (!name || st.getColumnType(1) != SQLITE_DATA_INTEGER) return null
                st.getLong(1)
            }
        } catch (e: SQLiteException) {
            // The table or column is missing. Other errors, such as locks and I/O, must be reported
            // as they are.
            if (e.code() == SQLITE_ERROR) return null
            throw e
        }
    val sql = "SELECT descript, last_modify, words_modify, practice_clear, language FROM db_info"
    val (info, language) =
        try {
            conn.query(sql) { st ->
                st.step()
                val info =
                    Info(
                        version,
                        st.text(0),
                        Language.OTHER,
                        st.getLong(1),
                        st.getLong(2),
                        Moment(st.getLong(3)),
                    )
                info to Language.fromKey(st.text(4))
            }
        } catch (e: SQLiteException) {
            // A future version may have other columns.
            if (version > Database.VERSION)
                return Info.of(Language.OTHER, "").copy(version = version)
            throw e
        }
    return when {
        language != null -> info.copy(language = language)
        // A future version may have more languages.
        version > Database.VERSION -> info
        else -> null
    }
}

/**
 * Creates a database with all its content at once. The file is removed on failure or cancellation.
 * Both "create" and "save as" use this. The version and the times of [info] are not used.
 * [progress] gets the number of words written.
 */
fun create(
    file: File,
    info: Info,
    words: List<Word>,
    cancel: Cancel,
    progress: (Int) -> Unit = {},
) = vocab {
    val folder = file.absoluteFile.parentFile ?: throw VocabException.NotFound()
    val temp = Files.createTempFile(folder.toPath(), ".new-", "").toFile()
    try {
        connect(temp).use { conn ->
            conn.execSQL("BEGIN")
            SCHEMA.forEach { conn.execSQL(it) }
            words.forEachIndexed { i, word ->
                if (i % STEP == 0) {
                    cancel.check()
                    progress(i)
                }
                insert(conn, word)
            }
            progress(words.size)
            // A new database keeps 0, so that synchronization does not take it for newer than
            // the remote one. A description alone is not worth replacing the remote content.
            val modify = if (words.isEmpty()) 0L else now()
            conn.execute(
                "INSERT INTO db_info VALUES (?, ?, ?, ?, ?, ?, ?)",
                NAME,
                Database.VERSION,
                info.descript,
                info.language.key,
                modify,
                modify,
                info.practiceClear.value,
            )
            cancel.check()
            conn.execSQL("COMMIT")
        }
        persist(temp, file, overwrite = false)
    } finally {
        removeWithJournal(temp)
    }
}

private enum class Change {
    WORDS,

    /** Synchronization always merges it, so it must not look like a change of the words. */
    PRACTICE,
}

class Database private constructor(private val conn: SQLiteConnection, info: Info) : Closeable {
    /** The content when the file was opened; later changes are not reflected here. */
    val info = info

    companion object {
        const val VERSION = 1L

        fun open(file: File): Database = vocab {
            val conn = connect(file)
            try {
                val info =
                    try {
                        readInfo(conn)
                    } catch (e: SQLiteException) {
                        if (e.code() == SQLITE_NOTADB) null else throw e
                    } ?: throw VocabException.NotOurs()
                if (info.access == Access.TOO_NEW) throw VocabException.TooNew(info.version)
                Database(conn, info)
            } catch (e: Throwable) {
                conn.close()
                throw e
            }
        }
    }

    override fun close() = conn.close()

    /** Reads everything, sorted by number. [progress] gets the number of words read. */
    fun words(cancel: Cancel, progress: (Int) -> Unit = {}): List<Word> = vocab {
        // One transaction, so that all tables are from the same moment.
        val inTransaction = conn.inTransaction()
        if (!inTransaction) conn.execSQL("BEGIN")
        try {
            readWords(cancel, progress)
        } finally {
            if (!inTransaction) conn.execSQL("ROLLBACK")
        }
    }

    private fun readWords(cancel: Cancel, progress: (Int) -> Unit): List<Word> {
        val words = ArrayList<Word>()
        conn.query(
            "SELECT id, created, modified, word, reading, pos, meaning, note, transitivity, " +
                "verb_group FROM words ORDER BY id",
        ) { st ->
            while (st.step()) {
                words.add(word(st))
                if (words.size % STEP == 0) {
                    cancel.check()
                    progress(words.size)
                }
            }
        }
        progress(words.size)
        val index = HashMap<Long, Int>()
        words.forEachIndexed { i, w -> index[w.id] = i }
        val forms = Array(words.size) { ArrayList<Form>() }
        val sentences = Array(words.size) { ArrayList<Sentence>() }
        val tags = Array(words.size) { ArrayList<String>() }
        val logs = Array(words.size) { ArrayList<Answer>() }
        // Rows without a word can only come from other programs.
        fun rest(sql: String, add: (Int, SQLiteStatement) -> Unit) {
            conn.query(sql) { st ->
                var done = 0
                while (st.step()) {
                    index[st.getLong(0)]?.let { add(it, st) }
                    done++
                    if (done % STEP == 0) cancel.check()
                }
            }
        }
        rest("SELECT word_id, label, value, reading FROM word_forms ORDER BY word_id, seq") { i, st
            ->
            forms[i].add(Form(st.text(1), st.text(2), st.text(3)))
        }
        rest("SELECT word_id, sentence, translation FROM sentences ORDER BY word_id, seq") { i, st
            ->
            sentences[i].add(Sentence(st.text(1), st.text(2)))
        }
        rest("SELECT word_id, name FROM tags ORDER BY rowid") { i, st -> tags[i].add(st.text(1)) }
        rest("SELECT word_id, time, item, result FROM practice ORDER BY word_id, time") { i, st ->
            val bad = { VocabException.BadWord(words[i].id) }
            val time = st.integer(1)?.let { Moment.fromDb(it) } ?: throw bad()
            val outcome = st.integer(3)?.let { Outcome.fromDb(it) } ?: throw bad()
            logs[i].add(Answer(time, st.text(2), outcome))
        }
        cancel.check()
        return words.mapIndexed { i, w ->
            w.copy(
                entry = w.entry.copy(forms = forms[i], sentences = sentences[i], tags = tags[i]),
                log = logs[i],
            )
        }
    }

    fun setDescript(descript: String, cancel: Cancel) =
        write(Change.WORDS, cancel) {
            conn.execute("UPDATE db_info SET descript = ?", descript.trim())
        }

    /** Returns the new word. Its number is the current Unix time, or the next free one. */
    fun add(entry: Entry, cancel: Cancel): Word =
        write(Change.WORDS, cancel) {
            val word = Word(freeId(now()), entry.tidy(), Moment.now(), now())
            insert(conn, word)
            word
        }

    /** Returns the entry as it was stored. */
    fun update(id: Long, entry: Entry, cancel: Cancel): Entry =
        write(Change.WORDS, cancel) {
            val e = entry.tidy()
            val changed =
                conn.execute(
                    "UPDATE words SET word = ?, reading = ?, pos = ?, meaning = ?, note = ?, " +
                        "transitivity = ?, verb_group = ?, modified = MAX(?, modified + 1) " +
                        "WHERE id = ?",
                    e.word,
                    e.reading,
                    e.cls,
                    e.meanings.joinToString("\n"),
                    e.note,
                    e.transitivity?.key ?: "",
                    e.group?.key ?: "",
                    now(),
                    id,
                )
            if (changed == 0) throw VocabException.NotFound()
            for (table in listOf("word_forms", "sentences", "tags")) {
                conn.execute("DELETE FROM $table WHERE word_id = ?", id)
            }
            insertDetails(conn, id, e)
            e
        }

    /** Deletes the word with its answers. */
    fun delete(id: Long, cancel: Cancel) =
        write(Change.WORDS, cancel) {
            if (conn.execute("DELETE FROM words WHERE id = ?", id) == 0) {
                throw VocabException.NotFound()
            }
        }

    /** Stores the answer to one question, and returns its items for [Word.log]. */
    fun record(id: Long, items: List<Pair<String, Outcome>>, cancel: Cancel): List<Answer> =
        write(Change.PRACTICE, cancel) {
            if (!exists("SELECT 1 FROM words WHERE id = ?", id)) throw VocabException.NotFound()
            // Every question needs its own time, and must not count as cleared.
            val last =
                conn.long(
                    "SELECT MAX(practice_clear, COALESCE(" +
                        "(SELECT MAX(time) FROM practice WHERE word_id = ?), 0)) FROM db_info",
                    id,
                )
            val next = Moment.fromDb(last)?.nextSecond()
            val time = listOfNotNull(next).fold(Moment.now()) { a, b -> maxOf(a, b) }
            val answers = items.map { (item, outcome) -> Answer(time, item, outcome) }
            insertLog(conn, id, answers)
            answers
        }

    /** Deletes all answers, also those that other devices will bring with them. */
    fun clearPractice(cancel: Cancel) =
        write(Change.PRACTICE, cancel) {
            conn.execute(
                "UPDATE db_info SET practice_clear = MAX(?, practice_clear, " +
                    "COALESCE((SELECT MAX(time) FROM practice), 0))",
                Moment.now().value,
            )
            conn.execute("DELETE FROM practice")
        }

    /** What [import] would do, without changing anything. */
    fun previewImport(words: List<Word>, cancel: Cancel): Imported {
        val known = byKey(words(cancel))
        var imported = Imported()
        for (word in words) {
            val old = known[word.entry.key]
            imported =
                if (old == null) imported.copy(added = imported.added + 1)
                else {
                    val tagged = if (newTags(old, word).isEmpty()) 0 else 1
                    imported.copy(
                        skipped = imported.skipped + 1,
                        tagged = imported.tagged + tagged,
                    )
                }
        }
        return imported
    }

    /**
     * Adds the words of another book under new numbers. Of those that are there already, only the
     * tags are taken.
     */
    fun import(
        language: Language,
        words: List<Word>,
        withLog: Boolean,
        cancel: Cancel,
        progress: (Int) -> Unit = {},
    ): Imported {
        if (language != info.language) throw VocabException.OtherLanguage()
        val known = byKey(words(cancel))
        return write(Change.WORDS, cancel) {
            var added = 0
            var skipped = 0
            var tagged = 0
            val touched = HashSet<Long>()
            var id = now()
            words.forEachIndexed { i, word ->
                if (i % STEP == 0) {
                    cancel.check()
                    progress(i)
                }
                val old = known[word.entry.key]
                if (old != null) {
                    skipped++
                    val tags = newTags(old, word)
                    for (tag in tags) {
                        conn.execute("INSERT OR IGNORE INTO tags VALUES (?, ?)", old.id, tag)
                        if (touched.add(old.id)) {
                            conn.execute(
                                "UPDATE words SET modified = MAX(?, modified + 1) WHERE id = ?",
                                now(),
                                old.id,
                            )
                        }
                    }
                    if (tags.isNotEmpty()) tagged++
                    return@forEachIndexed
                }
                id = freeId(id)
                insert(conn, word.copy(id = id, log = if (withLog) word.log else emptyList()))
                added++
            }
            progress(words.size)
            Imported(added, skipped, tagged)
        }
    }

    private fun exists(sql: String, vararg args: Any?): Boolean =
        conn.query(sql, *args) { it.step() }

    private fun freeId(from: Long): Long {
        var id = from
        while (exists("SELECT 1 FROM words WHERE id = ?", id)) id++
        return id
    }

    /**
     * The change and its time share one SQLite transaction; failure or cancellation undoes both.
     */
    private fun <T> write(change: Change, cancel: Cancel, work: () -> T): T = vocab {
        // Wait for the lock here instead of in SQLite, so that waiting can be cancelled.
        conn.execSQL("PRAGMA busy_timeout = 0")
        try {
            val before = conn.totalChanges()
            retryBusy(cancel) { conn.execSQL("BEGIN IMMEDIATE") }
            try {
                val out = work()
                if (conn.totalChanges() != before) {
                    // They must grow, or synchronization would miss the change: the current time
                    // alone is not enough within the same second or after the clock was set back.
                    conn.execute(
                        "UPDATE db_info SET last_modify = MAX(?1, last_modify + 1), " +
                            "words_modify = IIF(?2, MAX(?1, words_modify + 1), words_modify)",
                        now(),
                        change == Change.WORDS,
                    )
                    retryBusy(cancel) { conn.execSQL("COMMIT") }
                }
                out
            } finally {
                if (conn.inTransaction()) conn.execSQL("ROLLBACK")
            }
        } finally {
            conn.execSQL("PRAGMA busy_timeout = $BUSY_TIMEOUT_MS")
        }
    }
}

private fun retryBusy(cancel: Cancel, block: () -> Unit) {
    val start = System.nanoTime()
    while (true) {
        cancel.check()
        try {
            return block()
        } catch (e: SQLiteException) {
            val waited = (System.nanoTime() - start) / 1_000_000
            if (e.code() != SQLITE_BUSY || waited >= BUSY_TIMEOUT_MS) throw e
            Thread.sleep(50)
        }
    }
}

/** The first one of several equal words. */
private fun byKey(words: List<Word>): Map<Triple<String, String, String>, Word> {
    val map = HashMap<Triple<String, String, String>, Word>()
    for (w in words) map.putIfAbsent(w.entry.key, w)
    return map
}

private fun newTags(old: Word, new: Word): List<String> =
    new.entry.tags.filter { it !in old.entry.tags }

/** Without forms, sentences, tags and answers. */
private fun word(st: SQLiteStatement): Word {
    val id = st.getLong(0)
    val created = st.integer(1)?.let { Moment.fromDb(it) } ?: throw VocabException.BadWord(id)
    val modified = st.integer(2) ?: throw VocabException.BadWord(id)
    val entry =
        Entry(
            word = st.text(3),
            reading = st.text(4),
            cls = st.text(5),
            meanings = distinct(st.text(6).lines()),
            note = st.text(7),
            transitivity = Transitivity.fromKey(st.text(8)),
            group = VerbGroup.fromKey(st.text(9)),
        )
    return Word(id, entry, created, modified)
}

private fun insert(conn: SQLiteConnection, word: Word) {
    val e = word.entry
    conn.execute(
        "INSERT INTO words VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        word.id,
        e.word,
        e.reading,
        e.cls,
        e.meanings.joinToString("\n"),
        e.note,
        e.transitivity?.key ?: "",
        e.group?.key ?: "",
        word.created.value,
        word.modified,
    )
    insertDetails(conn, word.id, e)
    insertLog(conn, word.id, word.log)
}

private fun insertDetails(conn: SQLiteConnection, id: Long, e: Entry) {
    e.forms.forEachIndexed { i, f ->
        conn.execute(
            "INSERT INTO word_forms VALUES (?, ?, ?, ?, ?)",
            id,
            i,
            f.label,
            f.value,
            f.reading,
        )
    }
    e.sentences.forEachIndexed { i, s ->
        conn.execute("INSERT INTO sentences VALUES (?, ?, ?, ?)", id, i, s.text, s.translation)
    }
    for (tag in e.tags) conn.execute("INSERT INTO tags VALUES (?, ?)", id, tag)
}

private fun insertLog(conn: SQLiteConnection, id: Long, log: List<Answer>) {
    for (a in log) {
        conn.execute(
            "INSERT INTO practice VALUES (?, ?, ?, ?)",
            id,
            a.time.value,
            a.item,
            a.outcome.db,
        )
    }
}

internal fun now(): Long = System.currentTimeMillis() / 1000
