// The SQLite database; see `doc/easyhealthrecord/schema.md` for the format.
//
// A `Database` is open only for the duration of one operation. Files are therefore not locked by
// this program when they are renamed, backed up or replaced by synchronization.
package tw.idv.woofdog.easyhealthrecord.health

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

private const val NAME = "Easy Health Record"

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
        """CREATE TABLE db_body_weight (
        id INTEGER NOT NULL UNIQUE,
        date INTEGER NOT NULL,
        weight REAL NOT NULL,
        fat REAL NOT NULL,
        int_fat REAL NOT NULL,
        bmi REAL NOT NULL,
        wc REAL NOT NULL,
        bone REAL NOT NULL,
        muscle REAL NOT NULL,
        water REAL NOT NULL,
        metabolic INTEGER NOT NULL,
        age INTEGER NOT NULL,
        comment TEXT,
        PRIMARY KEY(id))""",
        """CREATE TABLE db_blood_pressure (
        id INTEGER NOT NULL UNIQUE,
        date INTEGER NOT NULL,
        systolic INTEGER NOT NULL,
        diastolic INTEGER NOT NULL,
        pulse INTEGER NOT NULL,
        comment TEXT,
        PRIMARY KEY(id))""",
        """CREATE TABLE db_blood_glucose (
        id INTEGER NOT NULL UNIQUE,
        date INTEGER NOT NULL,
        glucose REAL NOT NULL,
        meal INTEGER NOT NULL,
        comment TEXT,
        PRIMARY KEY(id))""",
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

private val driver by lazy { BundledSQLiteDriver() }

private val codePattern = Regex("""Error code: (\d+)""")

/** The primary result code of an error from SQLite. */
internal fun SQLiteException.code(): Int =
    codePattern.find(message ?: "")?.groupValues?.get(1)?.toInt()?.and(0xff) ?: SQLITE_ERROR

/** Turns errors of SQLite and I/O into [HealthException]. */
internal inline fun <T> health(block: () -> T): T =
    try {
        block()
    } catch (e: SQLiteException) {
        throw HealthException.Sqlite(e.code(), e)
    } catch (e: IOException) {
        throw HealthException.Io(e)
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
fun probe(file: File): Info? = health {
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
    records: Records,
    cancel: Cancel,
    progress: (Int) -> Unit = {},
) = health {
    val folder = file.absoluteFile.parentFile ?: throw HealthException.NotFound()
    val temp = Files.createTempFile(folder.toPath(), ".new-", "").toFile()
    try {
        connect(temp).use { conn ->
            conn.execSQL("BEGIN")
            SCHEMA.forEach { conn.execSQL(it) }
            insertAll(conn, records, cancel, progress)
            // A new database keeps 0, so that synchronization does not take it for newer than
            // the remote one. A description alone is not worth replacing the remote content.
            conn.execute(
                "INSERT INTO db_info (name, version, descript, last_modify) VALUES (?, ?, ?, ?)",
                NAME,
                Database.VERSION,
                descript.ifEmpty { null },
                if (records.count == 0) 0L else now(),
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
fun stamp(file: File, lastModify: Long): Unit = health {
    connect(file).use { it.execute("UPDATE db_info SET last_modify = ?", lastModify) }
}

class Database private constructor(private val conn: SQLiteConnection, info: Info) : Closeable {
    /** The content when the file was opened; later changes are not reflected here. */
    val info = info

    companion object {
        const val VERSION = 2L

        fun open(file: File): Database = health {
            val conn = connect(file)
            try {
                val info =
                    try {
                        readInfo(conn)
                    } catch (e: SQLiteException) {
                        if (e.code() == SQLITE_NOTADB) null else throw e
                    } ?: throw HealthException.NotOurs()
                if (info.access == Access.TOO_NEW) throw HealthException.TooNew(info.version)
                Database(conn, info)
            } catch (e: Throwable) {
                conn.close()
                throw e
            }
        }
    }

    override fun close() = conn.close()

    /** Reads all records of a kind, sorted by time and number. [progress] gets the rows read. */
    fun records(kind: Kind, cancel: Cancel, progress: (Int) -> Unit = {}): List<Record> = health {
        // Version 1 has no waistline.
        val columns =
            kind.fields.joinToString(", ") {
                if (it.name == "wc" && info.version < 2) "0" else it.name
            }
        val meal = if (kind == Kind.GLUCOSE) "meal" else "0"
        val list = ArrayList<Record>()
        conn.query(
            "SELECT id, date, comment, $meal, $columns FROM ${kind.table} ORDER BY id",
        ) { st ->
            while (st.step()) {
                list.add(record(st, kind))
                if (list.size % STEP == 0) {
                    cancel.check()
                    progress(list.size)
                }
            }
        }
        cancel.check()
        progress(list.size)
        // Rows arrive sorted by number, and the sort is stable, so the order within a minute stays.
        list.sortedBy { it.entry.time }
    }

    /** Reads everything. [progress] gets the number of rows read so far. */
    fun all(cancel: Cancel, progress: (Int) -> Unit = {}): Records {
        var records = Records()
        var before = 0
        for (kind in Kind.entries) {
            val list = records(kind, cancel) { progress(before + it) }
            records = records.with(kind, list)
            before += list.size
        }
        return records
    }

    private fun record(st: SQLiteStatement, kind: Kind): Record {
        val id = st.getLong(0)
        val bad = { HealthException.BadRecord(id) }
        if (st.getColumnType(1) != SQLITE_DATA_INTEGER) throw bad()
        val time = Moment.fromDb(st.getLong(1)) ?: throw bad()
        if (st.getColumnType(3) != SQLITE_DATA_INTEGER) throw bad()
        val meal = Meal.fromDb(st.getLong(3)) ?: throw bad()
        // Integer columns can be read as `REAL` too.
        val values =
            kind.fields.indices.map { i ->
                val type = st.getColumnType(4 + i)
                if (type != SQLITE_DATA_FLOAT && type != SQLITE_DATA_INTEGER) throw bad()
                Numbers.fromReal(st.getDouble(4 + i)) ?: throw bad()
            }
        return Record(id, Entry(time, values, meal, st.text(2)))
    }

    fun setDescript(descript: String, cancel: Cancel) =
        write(cancel) {
            conn.execute("UPDATE db_info SET descript = ?", descript)
        }

    /** Returns the number of the new record: the current Unix time, or the next free one. */
    fun add(kind: Kind, entry: Entry, cancel: Cancel): Long =
        write(cancel) {
            var id = now()
            while (exists("SELECT 1 FROM ${kind.table} WHERE id = ?", id)) id++
            insert(conn, kind, id, entry)
            id
        }

    fun update(kind: Kind, id: Long, entry: Entry, cancel: Cancel) =
        write(cancel) {
            val set = columns(kind).joinToString(", ") { "$it = ?" }
            val args = values(kind, entry) + id
            val changed =
                conn.execute("UPDATE ${kind.table} SET $set WHERE id = ?", *args.toTypedArray())
            if (changed == 0) throw HealthException.NotFound()
        }

    fun delete(kind: Kind, id: Long, cancel: Cancel) =
        write(cancel) {
            if (conn.execute("DELETE FROM ${kind.table} WHERE id = ?", id) == 0) {
                throw HealthException.NotFound()
            }
        }

    /** What [import] would add, without changing anything. */
    fun previewImport(records: Records, cancel: Cancel): Inserted = health {
        var inserted = Inserted()
        for (kind in Kind.entries) {
            val used =
                conn.query("SELECT id FROM ${kind.table}") { st ->
                    buildSet { while (st.step()) add(st.getLong(0)) }.toHashSet()
                }
            cancel.check()
            inserted = inserted.with(kind, records[kind].count { used.add(it.id) })
        }
        inserted
    }

    /**
     * Adds the content of another database. Existing numbers are skipped without comparing their
     * content, like the original.
     */
    fun import(records: Records, cancel: Cancel, progress: (Int) -> Unit = {}): Inserted =
        write(cancel) { insertAll(conn, records, cancel, progress) }

    private fun exists(sql: String, vararg args: Any?): Boolean =
        conn.query(sql, *args) {
            it.step()
        }

    /**
     * The change and `last_modify` share one SQLite transaction; failure or cancellation undoes
     * both.
     */
    private fun <T> write(cancel: Cancel, work: () -> T): T = health {
        if (info.access != Access.READ_WRITE) throw HealthException.ReadOnly()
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

/** Everything except for the number, in the order of [values]. */
private fun columns(kind: Kind): List<String> =
    listOf("date", "comment") +
        (if (kind == Kind.GLUCOSE) listOf("meal") else emptyList()) +
        kind.fields.map { it.name }

private fun values(kind: Kind, e: Entry): List<Any?> =
    listOf<Any?>(e.time.value, e.comment) +
        (if (kind == Kind.GLUCOSE) listOf(e.meal.db) else emptyList()) +
        // SQLite turns whole numbers into integers where the column wants them.
        e.values.map { Numbers.toReal(it) }

private fun insertSql(kind: Kind): String {
    val names = columns(kind)
    val marks = "?, ".repeat(names.size)
    return "INSERT OR IGNORE INTO ${kind.table} (${names.joinToString(", ")}, id) " +
        "VALUES ($marks?)"
}

private fun insert(conn: SQLiteConnection, kind: Kind, id: Long, e: Entry): Int =
    conn.execute(insertSql(kind), *(values(kind, e) + id).toTypedArray())

private fun insertAll(
    conn: SQLiteConnection,
    records: Records,
    cancel: Cancel,
    progress: (Int) -> Unit,
): Inserted {
    var inserted = Inserted()
    var done = 0
    for (kind in Kind.entries) {
        val start = conn.totalChanges()
        conn.query(insertSql(kind)) { st ->
            for (r in records[kind]) {
                if (done % STEP == 0) {
                    cancel.check()
                    progress(done)
                }
                st.bindAll((values(kind, r.entry) + r.id).toTypedArray())
                st.step()
                st.reset()
                done++
            }
        }
        inserted = inserted.with(kind, (conn.totalChanges() - start).toInt())
    }
    progress(done)
    return inserted
}

private fun now(): Long = System.currentTimeMillis() / 1000
