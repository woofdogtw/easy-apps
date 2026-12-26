// The SQLite database; see `doc/easycashaccount/schema.md` for the format.
//
// A `Database` is open only for the duration of one operation. Files are therefore not locked by
// this program when they are renamed, backed up or replaced by synchronization.
package tw.idv.woofdog.easycashaccount.ledger

import androidx.sqlite.SQLITE_DATA_FLOAT
import androidx.sqlite.SQLITE_DATA_INTEGER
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
import java.time.ZoneId

private const val NAME = "Easy Cash Account"

/** How long to wait for a file that another connection has locked. */
private const val BUSY_TIMEOUT_MS = 5000L

/** Progress is reported and cancellation checked once per this many rows. */
private const val STEP = 1000

private val SCHEMA =
    listOf(
        """CREATE TABLE db_info (
        name TEXT NOT NULL,
        version INTEGER NOT NULL,
        descript TEXT,
        last_modify INTEGER NOT NULL)""",
        "CREATE TABLE db_trans_type (type_name TEXT NOT NULL UNIQUE)",
        """CREATE TABLE db_transaction (
        no INTEGER NOT NULL UNIQUE,
        date INTEGER NOT NULL,
        type TEXT NOT NULL,
        in_out INTEGER NOT NULL,
        money REAL NOT NULL,
        descript TEXT,
        location TEXT,
        PRIMARY KEY(no))""",
    )

// Primary result codes of SQLite.
internal const val SQLITE_ERROR = 1
internal const val SQLITE_BUSY = 5
internal const val SQLITE_NOTADB = 26

enum class Access {
    /** An older format. */
    READ_ONLY,
    READ_WRITE,

    /** A format newer than this program. All it can do is ask the user to update. */
    TOO_NEW,
}

data class Info(
    val version: Long,
    val descript: String,
    /** Unix time of the last change. Synchronization uses it to tell which side is newer. */
    val lastModify: Long,
) {
    val access
        get() =
            when {
                version == Database.VERSION -> Access.READ_WRITE
                version < Database.VERSION -> Access.READ_ONLY
                else -> Access.TOO_NEW
            }
}

/** How much an import has added or would add. */
data class Inserted(val types: Int = 0, val transactions: Int = 0)

private val driver by lazy { BundledSQLiteDriver() }

private val codePattern = Regex("""Error code: (\d+)""")

/** The primary result code of an error from SQLite. */
internal fun SQLiteException.code(): Int =
    codePattern.find(message ?: "")?.groupValues?.get(1)?.toInt()?.and(0xff) ?: SQLITE_ERROR

/** Turns errors of SQLite and I/O into [LedgerException]. */
internal inline fun <T> ledger(block: () -> T): T =
    try {
        block()
    } catch (e: SQLiteException) {
        throw LedgerException.Sqlite(e.code(), e)
    } catch (e: IOException) {
        throw LedgerException.Io(e)
    }

/**
 * No `CREATE`: a missing file is an error. Opening for writing does not change the file, but lets
 * SQLite roll back a write that was cut off by a crash.
 */
private fun connect(file: File): SQLiteConnection {
    val conn = driver.open(file.path, SQLITE_OPEN_READWRITE or SQLITE_OPEN_FULLMUTEX)
    try {
        conn.execSQL("PRAGMA busy_timeout = $BUSY_TIMEOUT_MS")
    } catch (e: Throwable) {
        conn.close()
        throw e
    }
    return conn
}

private inline fun <T> SQLiteConnection.query(
    sql: String,
    vararg args: Any?,
    block: (SQLiteStatement) -> T,
): T =
    prepare(sql).use { st ->
        st.bindAll(args)
        block(st)
    }

private fun SQLiteStatement.bindAll(args: Array<out Any?>) {
    args.forEachIndexed { i, value ->
        when (value) {
            null -> bindNull(i + 1)
            is Long -> bindLong(i + 1, value)
            is Int -> bindLong(i + 1, value.toLong())
            is Double -> bindDouble(i + 1, value)
            is String -> bindText(i + 1, value)
            else -> error("unsupported value $value")
        }
    }
}

/** Runs a statement and returns how many rows it changed. */
private fun SQLiteConnection.execute(sql: String, vararg args: Any?): Int {
    query(sql, *args) { it.step() }
    return query("SELECT changes()") {
        it.step()
        it.getLong(0).toInt()
    }
}

private fun SQLiteConnection.totalChanges(): Long =
    query("SELECT total_changes()") {
        it.step()
        it.getLong(0)
    }

private fun SQLiteStatement.text(index: Int): String = if (isNull(index)) "" else getText(index)

/** Reads the basic data of a file. `null` when it is not a database of this program. */
fun probe(file: File): Info? = ledger {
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
    return try {
        conn.query("SELECT descript, last_modify FROM db_info LIMIT 1") { st ->
            st.step()
            Info(version, st.text(0), st.getLong(1))
        }
    } catch (e: SQLiteException) {
        // A future version may have changed these columns.
        if (version > Database.VERSION) Info(version, "", 0) else throw e
    }
}

/**
 * Creates a database with all its content at once. The file is removed on failure or cancellation.
 * Both "create" and "save as" use this. [progress] gets the number of rows written.
 */
fun create(
    file: File,
    descript: String,
    types: List<String>,
    transactions: List<Transaction>,
    cancel: Cancel,
    progress: (Int) -> Unit = {},
) = ledger {
    val folder = file.absoluteFile.parentFile ?: throw LedgerException.NotFound()
    val temp = Files.createTempFile(folder.toPath(), ".new-", "").toFile()
    try {
        connect(temp).use { conn ->
            conn.execSQL("BEGIN")
            SCHEMA.forEach { conn.execSQL(it) }
            insertAll(conn, types, transactions, cancel, progress)
            // A new database keeps 0, so that synchronization does not take it for newer than
            // the remote one. A description alone is not worth replacing the remote content.
            val empty = types.isEmpty() && transactions.isEmpty()
            conn.execute(
                "INSERT INTO db_info (name, version, descript, last_modify) VALUES (?, ?, ?, ?)",
                NAME,
                Database.VERSION,
                descript.ifEmpty { null },
                if (empty) 0L else now(),
            )
            cancel.check()
            conn.execSQL("COMMIT")
        }
        persist(temp, file, overwrite = false)
    } finally {
        removeWithJournal(temp)
    }
}

/** Sets the time of the last change, so that this file counts as the newest. */
fun stamp(file: File, lastModify: Long): Unit = ledger {
    connect(file).use { it.execute("UPDATE db_info SET last_modify = ?", lastModify) }
}

/** The types used by the transactions, in order of appearance. Used to save search results. */
fun typesIn(transactions: List<Transaction>): List<String> =
    transactions.map { it.entry.typeName }.distinct()

class Database private constructor(private val conn: SQLiteConnection, info: Info) : Closeable {
    /** The content when the file was opened; later changes are not reflected here. */
    val info = info

    companion object {
        const val VERSION = 2L

        fun open(file: File): Database = ledger {
            val conn = connect(file)
            try {
                val info =
                    try {
                        readInfo(conn)
                    } catch (e: SQLiteException) {
                        if (e.code() == SQLITE_NOTADB) null else throw e
                    } ?: throw LedgerException.NotLedger()
                if (info.access == Access.TOO_NEW) throw LedgerException.TooNew(info.version)
                Database(conn, info)
            } catch (e: Throwable) {
                conn.close()
                throw e
            }
        }
    }

    override fun close() = conn.close()

    /** In order of creation. The UI sorts them by language. */
    fun types(): List<String> = ledger {
        conn.query("SELECT type_name FROM db_trans_type ORDER BY rowid") { st ->
            buildList { while (st.step()) add(st.text(0)) }
        }
    }

    /** Reads all transactions, sorted by date and number. [progress] gets the rows read. */
    fun transactions(cancel: Cancel, progress: (Int) -> Unit = {}): List<Transaction> = ledger {
        val zone = ZoneId.systemDefault()
        val list = ArrayList<Transaction>()
        conn.query(
            "SELECT no, date, type, in_out, money, descript, location " +
                "FROM db_transaction ORDER BY no",
        ) { st ->
            while (st.step()) {
                list.add(transaction(st, zone))
                if (list.size % STEP == 0) {
                    cancel.check()
                    progress(list.size)
                }
            }
        }
        cancel.check()
        progress(list.size)
        // Rows arrive sorted by number, and the sort is stable, so the order within a day stays.
        list.sortedBy { it.entry.date }
    }

    private fun transaction(st: SQLiteStatement, zone: ZoneId): Transaction {
        val no = st.getLong(0)
        val bad = { LedgerException.BadTransaction(no) }
        if (st.getColumnType(1) != SQLITE_DATA_INTEGER) throw bad()
        val stored = st.getLong(1)
        val date =
            if (info.version < VERSION) {
                Date.fromV1(stored, zone)
            } else {
                stored.takeIf { it in Int.MIN_VALUE..Int.MAX_VALUE }?.let { Date(it.toInt()) }
            } ?: throw bad()
        if (st.getColumnType(3) != SQLITE_DATA_INTEGER) throw bad()
        val kind = Kind.fromDb(st.getLong(3)) ?: throw bad()
        val type = st.getColumnType(4)
        if (type != SQLITE_DATA_FLOAT && type != SQLITE_DATA_INTEGER) throw bad()
        val money = Money.fromReal(st.getDouble(4)) ?: throw bad()
        return Transaction(no, Entry(date, st.text(2), kind, money, st.text(5), st.text(6)))
    }

    fun setDescript(descript: String, cancel: Cancel) =
        write(cancel) {
            conn.execute("UPDATE db_info SET descript = ?", descript)
        }

    /** Returns the number of the new transaction: the current Unix time, or the next free one. */
    fun add(entry: Entry, cancel: Cancel): Long =
        write(cancel) {
            var no = now()
            while (exists("SELECT 1 FROM db_transaction WHERE no = ?", no)) no++
            insert(conn, no, entry)
            no
        }

    fun update(no: Long, entry: Entry, cancel: Cancel) =
        write(cancel) {
            val changed =
                conn.execute(
                    "UPDATE db_transaction SET date = ?, type = ?, in_out = ?, money = ?, " +
                        "descript = ?, location = ? WHERE no = ?",
                    entry.date.value,
                    entry.typeName,
                    entry.kind.db,
                    Money.toReal(entry.money),
                    entry.descript,
                    entry.location,
                    no,
                )
            if (changed == 0) throw LedgerException.NotFound()
        }

    fun delete(no: Long, cancel: Cancel) =
        write(cancel) {
            if (conn.execute("DELETE FROM db_transaction WHERE no = ?", no) == 0) {
                throw LedgerException.NotFound()
            }
        }

    fun addType(name: String, cancel: Cancel) {
        if (name.isEmpty()) throw LedgerException.EmptyType()
        write(cancel) {
            if (
                conn.execute("INSERT OR IGNORE INTO db_trans_type (type_name) VALUES (?)", name) ==
                    0
            ) {
                throw LedgerException.TypeExists()
            }
        }
    }

    /** How many transactions use this type. */
    fun typeUsage(name: String): Long = ledger { typeUsageOf(name) }

    private fun typeUsageOf(name: String): Long =
        conn.query("SELECT COUNT(*) FROM db_transaction WHERE type = ?", name) {
            it.step()
            it.getLong(0)
        }

    fun deleteType(name: String, cancel: Cancel) =
        write(cancel) {
            val used = typeUsageOf(name)
            if (used > 0) throw LedgerException.TypeInUse(used)
            if (conn.execute("DELETE FROM db_trans_type WHERE type_name = ?", name) == 0) {
                throw LedgerException.NotFound()
            }
        }

    /**
     * Renames a type together with its transactions and returns how many were updated.
     *
     * When the new name exists, the types are merged if [merge] is set; otherwise it is
     * [LedgerException.TypeExists].
     */
    fun renameType(from: String, to: String, merge: Boolean, cancel: Cancel): Int {
        if (to.isEmpty()) throw LedgerException.EmptyType()
        if (from == to) return 0
        return write(cancel) {
            val exists = exists("SELECT 1 FROM db_trans_type WHERE type_name = ?", to)
            val changed =
                when {
                    exists && !merge -> throw LedgerException.TypeExists()
                    exists -> conn.execute("DELETE FROM db_trans_type WHERE type_name = ?", from)
                    else ->
                        conn.execute(
                            "UPDATE db_trans_type SET type_name = ? WHERE type_name = ?",
                            to,
                            from,
                        )
                }
            if (changed == 0) throw LedgerException.NotFound()
            conn.execute("UPDATE db_transaction SET type = ? WHERE type = ?", to, from)
        }
    }

    /** What [import] would add, without changing anything. */
    fun previewImport(
        types: List<String>,
        transactions: List<Transaction>,
        cancel: Cancel,
    ): Inserted = ledger {
        val names = types().toHashSet()
        val numbers =
            conn.query("SELECT no FROM db_transaction") { st ->
                buildSet { while (st.step()) add(st.getLong(0)) }.toHashSet()
            }
        cancel.check()
        Inserted(types.count { names.add(it) }, transactions.count { numbers.add(it.no) })
    }

    /**
     * Adds the content of another database. Existing types and numbers are skipped without
     * comparing their content, like the original.
     */
    fun import(
        types: List<String>,
        transactions: List<Transaction>,
        cancel: Cancel,
        progress: (Int) -> Unit = {},
    ): Inserted = write(cancel) { insertAll(conn, types, transactions, cancel, progress) }

    private fun exists(sql: String, vararg args: Any?): Boolean =
        conn.query(sql, *args) {
            it.step()
        }

    /**
     * The change and `last_modify` share one SQLite transaction; failure or cancellation undoes
     * both.
     */
    private fun <T> write(cancel: Cancel, work: () -> T): T = ledger {
        if (info.access != Access.READ_WRITE) throw LedgerException.ReadOnly()
        // Wait for the lock here instead of in SQLite, so that waiting can be cancelled.
        conn.execSQL("PRAGMA busy_timeout = 0")
        try {
            val before = conn.totalChanges()
            retryBusy(cancel) { conn.execSQL("BEGIN IMMEDIATE") }
            try {
                val out = work()
                if (conn.totalChanges() != before) {
                    // It must grow, or synchronization would miss the change: the current time
                    // alone is not enough within the same second or after the clock was set back.
                    conn.execute(
                        "UPDATE db_info SET last_modify = MAX(?, last_modify + 1)",
                        now(),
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

private fun insert(conn: SQLiteConnection, no: Long, e: Entry): Int =
    conn.execute(
        "INSERT OR IGNORE INTO db_transaction " +
            "(no, date, type, in_out, money, descript, location) VALUES (?, ?, ?, ?, ?, ?, ?)",
        no,
        e.date.value,
        e.typeName,
        e.kind.db,
        Money.toReal(e.money),
        e.descript,
        e.location,
    )

private fun insertAll(
    conn: SQLiteConnection,
    types: List<String>,
    transactions: List<Transaction>,
    cancel: Cancel,
    progress: (Int) -> Unit,
): Inserted {
    var start = conn.totalChanges()
    conn.query("INSERT OR IGNORE INTO db_trans_type (type_name) VALUES (?)") { st ->
        for (name in types) {
            st.bindText(1, name)
            st.step()
            st.reset()
        }
    }
    val addedTypes = (conn.totalChanges() - start).toInt()
    start = conn.totalChanges()
    conn.query(
        "INSERT OR IGNORE INTO db_transaction " +
            "(no, date, type, in_out, money, descript, location) VALUES (?, ?, ?, ?, ?, ?, ?)",
    ) { st ->
        transactions.forEachIndexed { i, t ->
            if (i % STEP == 0) {
                cancel.check()
                progress(i)
            }
            val e = t.entry
            st.bindAll(
                arrayOf<Any?>(
                    t.no,
                    e.date.value,
                    e.typeName,
                    e.kind.db,
                    Money.toReal(e.money),
                    e.descript,
                    e.location,
                ),
            )
            st.step()
            st.reset()
        }
    }
    progress(transactions.size)
    return Inserted(addedTypes, (conn.totalChanges() - start).toInt())
}

private fun now(): Long = System.currentTimeMillis() / 1000
