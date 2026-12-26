// Ported from rust/apps/easycashaccount/tests/ledger.rs, so both versions behave the same.
package tw.idv.woofdog.easycashaccount.ledger

import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import androidx.sqlite.execSQL
import java.io.File
import java.io.StringWriter
import java.math.BigDecimal
import java.nio.file.Files
import java.time.LocalDate
import java.time.ZoneId
import kotlin.concurrent.thread
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Ignore
import org.junit.Test

private fun money(s: String) = BigDecimal(s)

private fun entry(
    date: Int,
    typeName: String,
    kind: Kind,
    amount: String,
    descript: String,
    location: String,
) = Entry(Date(date), typeName, kind, money(amount), descript, location)

private fun lunch() = entry(20260301, "Food", Kind.EXPENSE, "120.5", "Lunch", "Taipei")

private fun sample() =
    listOf(
            entry(20260115, "Salary", Kind.INCOME, "50000", "January", "Bank"),
            entry(20260115, "Food", Kind.EXPENSE, "0.1", "ABC Store", ""),
            entry(20260220, "Food", Kind.EXPENSE, "0.2", "", "abc market"),
            entry(20260220, "Transport", Kind.EXPENSE, "30", "Bus", "Taipei"),
            entry(20260301, "Food", Kind.BUDGET, "3000", "", ""),
        )
        .mapIndexed { i, e -> Transaction(100L + i, e) }

private fun go() = Cancel()

/** The Kotlin version quotes the column names and has an additional index. */
private const val KOTLIN =
    """
CREATE TABLE db_info ('name' TEXT NOT NULL,'version' INTEGER NOT NULL,
'descript' TEXT,'last_modify' INTEGER NOT NULL);
CREATE UNIQUE INDEX db_info_idx_name ON db_info (name);
CREATE TABLE db_trans_type ('type_name' TEXT NOT NULL UNIQUE);
CREATE TABLE db_transaction ('no' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'type' TEXT NOT NULL, 'in_out' INTEGER NOT NULL,'money' REAL NOT NULL,'descript' TEXT,
'location' TEXT,PRIMARY KEY(no));
INSERT INTO db_info (name, version, last_modify) VALUES ('Easy Cash Account', 2, 5);
"""

/** Expects [block] to throw [T] and returns it. */
private inline fun <reified T : Throwable> assertFails(message: String = "", block: () -> Unit): T {
    try {
        block()
    } catch (e: Throwable) {
        if (e is T) return e
        throw AssertionError("$message: expected ${T::class.simpleName}, got $e", e)
    }
    fail("$message: expected ${T::class.simpleName}")
    error("unreachable")
}

private fun assertMoney(expected: String, actual: BigDecimal?) {
    assertTrue("$actual != $expected", actual != null && actual.compareTo(money(expected)) == 0)
}

/** A plain connection, like another program or another version. */
private fun raw(file: File) = BundledSQLiteDriver().open(file.path)

class LedgerTest {
    private val folders = mutableListOf<File>()

    private fun folder(): File = Files.createTempDirectory("ledger").toFile().also { folders += it }

    @After fun cleanUp() = folders.forEach { it.deleteRecursively() }

    private fun File.create(name: String, descript: String, list: List<Transaction>): File {
        val file = File(this, name)
        create(file, descript, typesIn(list), list, go())
        return file
    }

    /** Created with plain SQL, like files of the other versions. */
    private fun File.sql(name: String, sql: String): File {
        val file = File(this, name)
        raw(file).use { conn ->
            sql.split(";")
                .map { part ->
                    part.lines().filterNot { it.trim().startsWith("--") }.joinToString("\n").trim()
                }
                .filter { it.isNotEmpty() }
                .forEach { conn.execSQL(it) }
        }
        return file
    }

    private fun File.fileNames() = list()!!.sorted()

    private fun open(file: File) = Database.open(file)

    private fun load(file: File) = open(file).use { it.transactions(go()) }

    private fun lastModify(file: File) = probe(file)!!.lastModify

    private fun <T> withDb(file: File, block: (Database) -> T) = open(file).use(block)

    // Creating and reading

    @Test
    fun createsAndReadsBack() {
        val dir = folder()
        val file = dir.create("a.db", "Home", sample())
        val info = probe(file)!!
        assertEquals(
            Triple(2L, "Home", Access.READ_WRITE),
            Triple(info.version, info.descript, info.access),
        )
        assertTrue(info.lastModify > 1_700_000_000)
        assertEquals(sample(), load(file))
        assertEquals(listOf("Salary", "Food", "Transport"), withDb(file) { it.types() })
        assertEquals(listOf("a.db"), dir.fileNames())
    }

    @Test
    fun anEmptyDatabaseIsNeverNewerThanTheRemote() {
        val file = folder().create("a.db", "", emptyList())
        assertEquals(0L, lastModify(file))
        withDb(file) { it.setDescript("Notes", go()) }
        assertTrue(lastModify(file) > 1_700_000_000)
    }

    @Test
    fun createNeverOverwrites() {
        val dir = folder()
        val file = dir.create("a.db", "", sample())
        assertFails<LedgerException.FileExists> { create(file, "", emptyList(), emptyList(), go()) }
        assertEquals(5, load(file).size)
        assertEquals(listOf("a.db"), dir.fileNames())
    }

    @Test
    fun cancelledCreateLeavesNothing() {
        val dir = folder()
        val cancel = go()
        assertFails<LedgerException.Cancelled> {
            create(File(dir, "a.db"), "", emptyList(), sample(), cancel) { cancel.cancel() }
        }
        assertTrue(dir.fileNames().isEmpty())
    }

    @Test
    fun readsFilesFromTheKotlinVersion() {
        val file =
            folder()
                .sql(
                    "k.db",
                    "$KOTLIN INSERT INTO db_transaction " +
                        "VALUES (7, 20240229, 'Food', 1, 100, NULL, NULL);",
                )
        assertEquals("", probe(file)!!.descript)
        val expected = entry(20240229, "Food", Kind.EXPENSE, "100", "", "")
        assertEquals(listOf(Transaction(7, expected)), load(file))
        withDb(file) { it.add(lunch(), go()) }
        assertEquals(2, load(file).size)
    }

    @Test
    fun sortsByDateThenNumber() {
        val list = sample().reversed().toMutableList()
        list[0] = list[0].copy(no = 999)
        val file = folder().create("a.db", "", list)
        val order = load(file).map { it.entry.date.value to it.no }
        assertEquals(
            listOf(
                20260115 to 100L,
                20260115 to 101L,
                20260220 to 102L,
                20260220 to 103L,
                20260301 to 999L,
            ),
            order,
        )
    }

    @Test
    fun rejectsOtherFiles() {
        val dir = folder()
        File(dir, "text.db").writeText("hello, this is not a database".repeat(100))
        File(dir, "empty.db").writeText("")
        dir.sql("other.db", "CREATE TABLE t (x)")
        dir.sql("ehr.db", KOTLIN.replace("Easy Cash Account", "Easy Health Record"))
        dir.sql("norow.db", KOTLIN.replace("INSERT", "-- "))
        for (name in listOf("text.db", "empty.db", "other.db", "ehr.db", "norow.db")) {
            assertNull(name, probe(File(dir, name)))
            assertFails<LedgerException.NotLedger>(name) { Database.open(File(dir, name)) }
        }
        assertFails<LedgerException.Sqlite> { probe(File(dir, "missing.db")) }
        assertFalse(File(dir, "missing.db").exists())
    }

    @Test
    fun newerVersionsAreListedButNotOpened() {
        val file =
            folder()
                .sql(
                    "new.db",
                    """CREATE TABLE db_info (name TEXT, version INTEGER);
               INSERT INTO db_info VALUES ('Easy Cash Account', 3);""",
                )
        assertEquals(Access.TOO_NEW, probe(file)!!.access)
        assertEquals(3L, assertFails<LedgerException.TooNew> { Database.open(file) }.version)
    }

    @Test
    fun oldVersionsAreReadOnlyAndCanBeSavedAsVersion2() {
        val dir = folder()
        val midnight = LocalDate.of(2013, 5, 1).atStartOfDay(ZoneId.systemDefault()).toEpochSecond()
        val file =
            dir.sql(
                "old.db",
                KOTLIN.replace("', 2, 5)", "', 1, 5)") +
                    """INSERT INTO db_trans_type VALUES ('Food');
                   INSERT INTO db_transaction VALUES (7, $midnight, 'Food', 1, 100, 'x', 'y');""",
            )
        val before = file.readBytes()
        val new = File(dir, "new.db")
        withDb(file) { database ->
            assertEquals(Access.READ_ONLY, database.info.access)
            assertFails<LedgerException.ReadOnly> { database.add(lunch(), go()) }
            assertFails<LedgerException.ReadOnly> { database.delete(7, go()) }
            assertFails<LedgerException.ReadOnly> { database.addType("New", go()) }
            assertFails<LedgerException.ReadOnly> { database.setDescript("New", go()) }
            val list = database.transactions(go())
            assertEquals(Date(20130501), list[0].entry.date)
            create(new, "Future", database.types(), list, go())
            assertEquals(list, load(new))
        }
        assertEquals(Access.READ_WRITE, withDb(new) { it.info.access })
        assertArrayEquals(before, file.readBytes())
    }

    @Test
    fun versionOneDatesAreLocalMidnight() {
        // 2013-05-01 00:00 +08:00 is the previous day in UTC.
        assertEquals(Date(20130501), Date.fromV1(1_367_337_600, ZoneId.of("Asia/Taipei")))
        assertNull(Date.fromV1(Long.MAX_VALUE, ZoneId.of("Asia/Taipei")))
    }

    @Test
    fun readingDoesNotChangeTheFile() {
        val dir = folder()
        val plain = dir.create("a.db", "", sample())
        val wal = dir.create("wal.db", "", sample())
        raw(wal).use { it.prepare("PRAGMA journal_mode = wal").use { st -> st.step() } }
        for (file in listOf(plain, wal)) {
            val before = file.readBytes()
            load(file)
            probe(file)
            assertArrayEquals(file.name, before, file.readBytes())
        }
        assertEquals(listOf("a.db", "wal.db"), dir.fileNames())
    }

    @Test
    fun recoversAfterACrashInTheMiddleOfAWrite() {
        val dir = folder()
        val file = dir.create("a.db", "", sample())
        val other = folder()
        // Copying the file and its journal during a write is like losing power at that moment.
        raw(file).use { conn ->
            conn.execSQL("PRAGMA cache_size = 1")
            conn.execSQL("BEGIN")
            conn.execSQL("DELETE FROM db_transaction")
            conn.prepare("INSERT INTO db_trans_type VALUES (?)").use { st ->
                for (i in 0 until 2000) {
                    st.bindText(1, "type $i")
                    st.step()
                    st.reset()
                }
            }
            File(dir, "a.db").copyTo(File(other, "a.db"))
            File(dir, "a.db-journal").copyTo(File(other, "a.db-journal"))
            conn.execSQL("ROLLBACK")
        }
        assertTrue(probe(File(other, "a.db")) != null)
        assertEquals(sample(), load(File(other, "a.db")))
        assertEquals(listOf("a.db"), other.fileNames())
    }

    @Test
    fun reportsDamagedTransactions() {
        for (values in
            listOf(
                "(7, 20240101, 'x', 9, 1, '', '')",
                "(7, 20240101, 'x', 1, 'abc', '', '')",
                "(7, 20240101, 'x', 1, 1e300, '', '')",
                "(7, 'abc', 'x', 1, 1, '', '')",
            )) {
            val file = folder().sql("a.db", "$KOTLIN INSERT INTO db_transaction VALUES $values;")
            val e = assertFails<LedgerException.BadTransaction>(values) { load(file) }
            assertEquals(7L, e.no)
        }
    }

    @Test
    fun loadingReportsProgressAndCanBeCancelled() {
        val list = (0L until 2500L).map { Transaction(it, lunch()) }
        val file = folder().create("a.db", "", list)
        val seen = mutableListOf<Int>()
        withDb(file) { it.transactions(go()) { n -> seen += n } }
        assertEquals(listOf(1000, 2000, 2500), seen)
        val cancel = go()
        assertFails<LedgerException.Cancelled> {
            withDb(file) { it.transactions(cancel) { cancel.cancel() } }
        }
    }

    // Changes

    @Test
    fun addsUpdatesAndDeletes() {
        val file = folder().create("a.db", "", emptyList())
        val no = withDb(file) { it.add(lunch(), go()) }
        assertTrue(no > 1_700_000_000)
        assertEquals(listOf(Transaction(no, lunch())), load(file))
        val changed = entry(20251231, "Transport", Kind.BUDGET, "-3", "it's \"quoted\"", "")
        withDb(file) { it.update(no, changed, go()) }
        assertEquals(listOf(Transaction(no, changed)), load(file))
        withDb(file) { it.delete(no, go()) }
        assertTrue(load(file).isEmpty())
        assertFails<LedgerException.NotFound> { withDb(file) { it.delete(no, go()) } }
        assertFails<LedgerException.NotFound> { withDb(file) { it.update(no, lunch(), go()) } }
    }

    @Test
    fun numbersNeverCollide() {
        val file = folder().create("a.db", "", emptyList())
        val numbers = withDb(file) { db -> (0 until 5).map { db.add(lunch(), go()) } }
        assertEquals(5, numbers.distinct().size)
        assertEquals(numbers.sorted(), numbers)
    }

    @Test
    fun everyChangeMovesLastModifyForward() {
        val file = folder().create("a.db", "", sample())
        // The clock has been ahead.
        val future = 4_000_000_000L
        raw(file).use { it.execSQL("UPDATE db_info SET last_modify = $future") }
        var expected = future
        withDb(file) { db ->
            val check = { block: () -> Unit ->
                block()
                expected++
                assertEquals(expected, lastModify(file))
            }
            check { db.add(lunch(), go()) }
            check { db.update(100, lunch(), go()) }
            check { db.delete(100, go()) }
            check { db.addType("New", go()) }
            check { db.renameType("New", "Newer", false, go()) }
            check { db.deleteType("Newer", go()) }
            check { db.setDescript("Notes", go()) }
        }
    }

    @Test
    fun failuresAndNoOpsKeepLastModify() {
        val file = folder().create("a.db", "", sample())
        val before = file.readBytes()
        withDb(file) { db ->
            assertFails<LedgerException> { db.delete(1, go()) }
            assertFails<LedgerException> { db.addType("Food", go()) }
            assertFails<LedgerException> { db.deleteType("Food", go()) }
            assertFails<LedgerException> { db.renameType("Food", "Salary", false, go()) }
            assertEquals(0, db.renameType("Food", "Food", false, go()))
            assertEquals(Inserted(), db.import(listOf("Food"), sample(), go()))
        }
        assertArrayEquals(before, file.readBytes())
    }

    @Test
    fun longDecimalsFromOtherVersionsSurviveAnUpdate() {
        val file =
            folder()
                .sql(
                    "a.db",
                    "$KOTLIN INSERT INTO db_transaction " +
                        "VALUES (7, 20240101, 'x', 1, 33.333333333333336, '', '');",
                )
        val t = load(file)[0]
        assertEquals("33.333", Money.display(t.entry.money))
        withDb(file) { it.update(7, t.entry.copy(descript = "changed text"), go()) }
        val stored =
            raw(file).use { conn ->
                conn.prepare("SELECT money FROM db_transaction").use {
                    it.step()
                    it.getDouble(0)
                }
            }
        assertEquals(33.333333333333336, stored, 0.0)
    }

    @Test
    fun aCancelledWriteChangesNothing() {
        val file = folder().create("a.db", "", sample())
        val before = file.readBytes()
        val cancelled = go().also { it.cancel() }
        assertFails<LedgerException.Cancelled> { withDb(file) { it.add(lunch(), cancelled) } }
        val cancel = go()
        val more = (1000L until 4000L).map { Transaction(it, lunch()) }
        assertFails<LedgerException.Cancelled> {
            withDb(file) {
                it.import(listOf("New"), more, cancel) { n -> if (n > 0) cancel.cancel() }
            }
        }
        assertArrayEquals(before, file.readBytes())
    }

    @Test
    fun cancelsWhileAnotherProgramHoldsTheLock() {
        val file = folder().create("a.db", "", sample())
        raw(file).use { other ->
            other.execSQL("BEGIN IMMEDIATE")
            val cancel = go()
            val start = System.nanoTime()
            var result: Throwable? = null
            val waiting = thread {
                result = runCatching { withDb(file) { it.add(lunch(), cancel) } }.exceptionOrNull()
            }
            Thread.sleep(300)
            cancel.cancel()
            waiting.join()
            assertTrue("$result", result is LedgerException.Cancelled)
            assertTrue((System.nanoTime() - start) / 1_000_000 < 2000)

            // It goes on by itself once the lock is released.
            result = null
            val again = thread {
                result = runCatching { withDb(file) { it.add(lunch(), go()) } }.exceptionOrNull()
            }
            Thread.sleep(300)
            other.execSQL("ROLLBACK")
            again.join()
            assertNull(result)
        }
        assertEquals(6, load(file).size)
    }

    // Types

    @Test
    fun managesTypes() {
        val file = folder().create("a.db", "", sample())
        withDb(file) { db ->
            assertFails<LedgerException.TypeExists> { db.addType("Food", go()) }
            assertFails<LedgerException.EmptyType> { db.addType("", go()) }
            assertEquals(
                3L,
                assertFails<LedgerException.TypeInUse> { db.deleteType("Food", go()) }.count,
            )
            assertEquals(3L, db.typeUsage("Food"))
            assertFails<LedgerException.EmptyType> { db.renameType("Food", "", false, go()) }
            assertFails<LedgerException.NotFound> { db.renameType("Missing", "x", false, go()) }

            assertEquals(3, db.renameType("Food", "Meals", false, go()))
            assertEquals(listOf("Salary", "Meals", "Transport"), db.types())

            assertFails<LedgerException.TypeExists> {
                db.renameType("Meals", "Transport", false, go())
            }
            assertEquals(3, db.renameType("Meals", "Transport", true, go()))
            assertEquals(listOf("Salary", "Transport"), db.types())
            assertEquals(4L, db.typeUsage("Transport"))

            db.addType("New", go())
            db.deleteType("New", go())
            assertEquals(listOf("Salary", "Transport"), db.types())
        }
    }

    @Test
    fun importSkipsExistingNumbersWithoutComparing() {
        val file = folder().create("a.db", "", sample())
        val incoming = listOf(Transaction(100, lunch()), Transaction(500, lunch()))
        val types = listOf("Food", "New")
        val preview = { withDb(file) { it.previewImport(types, incoming, go()) } }
        val expected = Inserted(types = 1, transactions = 1)
        assertEquals(expected, preview())
        assertEquals("the preview changes nothing", sample(), load(file))
        assertEquals(expected, withDb(file) { it.import(types, incoming, go()) })
        assertEquals(Inserted(), preview())
        val list = load(file)
        assertEquals(6, list.size)
        assertEquals(sample()[0], list[0])
    }

    // Files

    @Test
    fun checksFileNames() {
        assertEquals("\u5bb6\u7528.db", fileName(" \u5bb6\u7528 "))
        assertEquals("a.DB", fileName("a.DB"))
        assertEquals("2026.home.db", fileName("2026.home"))
        assertEquals("console.db", fileName("console"))
        for ((name, error) in
            listOf(
                "" to NameError.EMPTY,
                "  " to NameError.EMPTY,
                ".db" to NameError.EMPTY,
                "a/b" to NameError.FORBIDDEN,
                "a\\b" to NameError.FORBIDDEN,
                "a:b" to NameError.FORBIDDEN,
                "a?.db" to NameError.FORBIDDEN,
                "a\nb" to NameError.FORBIDDEN,
                ".a" to NameError.FORBIDDEN,
                "con" to NameError.RESERVED,
                "COM1.db" to NameError.RESERVED,
                "nul.x" to NameError.RESERVED,
            )) {
            assertEquals(
                name,
                error,
                assertFails<LedgerException.FileName>(name) { fileName(name) }.error,
            )
        }
        assertEquals(
            NameError.TOO_LONG,
            assertFails<LedgerException.FileName> { fileName("\u9577".repeat(100)) }.error,
        )
    }

    @Test
    fun listsDatabases() {
        val dir = folder()
        dir.create("b.db", "Two", emptyList())
        dir.create("A.db", "One", sample())
        dir.create(".hidden.db", "", emptyList())
        dir.sql("other.db", "CREATE TABLE t (x)")
        File(dir, "note.txt").writeText("")
        // A valid header with damaged content.
        val broken = File(dir, "A.db").readBytes()
        broken.fill(0xff.toByte(), 100)
        File(dir, "broken.db").writeBytes(broken)

        val seen = mutableListOf<Pair<Int, Int>>()
        val listing = list(dir) { n, total -> seen += n to total }
        assertEquals(
            listOf("A.db" to "One", "b.db" to "Two"),
            listing.files.map { it.name to it.info.descript },
        )
        assertEquals(listOf("broken.db"), listing.failed.map { it.first })
        assertEquals((0 to 4) to (4 to 4), seen.first() to seen.last())
        assertTrue(list(File(dir, "missing")).files.isEmpty())
    }

    @Test
    fun renamesAndDeletes() {
        val dir = folder()
        var file = dir.create("a.db", "", sample())
        dir.create("b.db", "", emptyList())
        assertFails<LedgerException.FileExists> { rename(file, "B.db") }
        file = rename(file, "A.db")
        file = rename(file, "c.db")
        assertEquals(5, load(file).size)
        assertEquals(listOf("b.db", "c.db"), dir.fileNames())
        File(dir, "c.db-journal").writeText("")
        delete(file)
        assertEquals(listOf("b.db"), dir.fileNames())
        assertFails<LedgerException> { delete(file) }
    }

    @Test
    fun copiesWithoutChangingAByte() {
        val dir = folder()
        val backup = folder()
        val file = dir.create("a.db", "", sample())
        val to = File(backup, "a.db")
        copy(file, to, false)
        assertArrayEquals(file.readBytes(), to.readBytes())

        withDb(file) { it.delete(100, go()) }
        assertFails<LedgerException.FileExists> { copy(file, to, false) }
        assertEquals(5, load(to).size)
        copy(file, to, true)
        assertEquals(4, load(to).size)

        assertFails<LedgerException.SameFile> { copy(file, file, true) }
        val other = dir.sql("other.db", "CREATE TABLE t (x)")
        assertFails<LedgerException.NotLedger> { copy(other, to, true) }
        assertEquals(4, load(to).size)
        assertEquals(listOf("a.db"), backup.fileNames())
    }

    // Amounts

    @Test
    fun parsesMoney() {
        for ((input, expected) in
            listOf(
                "120" to "120",
                " -0.125 " to "-0.125",
                "999999999999.999" to "999999999999.999",
            )) {
            assertMoney(expected, Money.parse(input).value)
        }
        for ((input, error) in
            listOf(
                " " to MoneyError.EMPTY,
                "abc" to MoneyError.NOT_NUMBER,
                "1+2" to MoneyError.NOT_NUMBER,
                "1,000" to MoneyError.NOT_NUMBER,
                "-" to MoneyError.NOT_NUMBER,
                ".5" to MoneyError.NOT_NUMBER,
                "5." to MoneyError.NOT_NUMBER,
                "--5" to MoneyError.NOT_NUMBER,
                "1e3" to MoneyError.NOT_NUMBER,
                "\uff11\uff12" to MoneyError.NOT_NUMBER,
                "0.1234" to MoneyError.TOO_MANY_DECIMALS,
                "1234567890123" to MoneyError.TOO_MANY_DIGITS,
            )) {
            assertEquals(input, error, Money.parse(input).error)
        }
    }

    @Test
    fun showsMoney() {
        for ((value, display, plain) in
            listOf(
                Triple("0", "0", "0"),
                Triple("120.500", "120.5", "120.5"),
                Triple("-1234567.8", "-1,234,567.8", "-1234567.8"),
                Triple("999.9995", "1,000", "1000"),
                Triple("-0.0001", "0", "0"),
                Triple("100", "100", "100"),
                Triple("123456", "123,456", "123456"),
            )) {
            assertEquals(
                value,
                display to plain,
                Money.display(money(value)) to Money.plain(money(value)),
            )
        }
    }

    @Test
    fun everyAllowedAmountSurvivesTheDatabase() {
        val amounts =
            listOf(
                "0.1",
                "0.001",
                "999999999999.999",
                "-999999999999.999",
                "123456789012.345",
                "0",
            )
        val list = amounts.mapIndexed { i, a ->
            Transaction(i.toLong(), entry(20260101, "x", Kind.INCOME, a, "", ""))
        }
        val file = folder().create("a.db", "", list)
        assertEquals(list, load(file))
    }

    // Search and statistics

    private fun found(conditions: Conditions) = search(sample(), conditions).map { it.no }

    @Test
    fun searches() {
        val food = Conditions(typeName = "OO")
        assertEquals(listOf(101L, 102L, 104L), found(food))
        assertEquals(listOf(101L, 102L), found(food.copy(kind = Kind.EXPENSE)))
        assertEquals(
            listOf(100L, 101L, 102L, 104L),
            found(food.copy(kind = Kind.INCOME, any = true)),
        )
        assertEquals(listOf(101L), found(Conditions(descript = "abc")))
        assertEquals(listOf(102L), found(Conditions(location = "ABC")))
        // `%` and `_` are not wildcards.
        assertTrue(found(Conditions(descript = "%")).isEmpty())
        assertEquals(
            listOf(100L, 101L, 102L, 103L),
            found(Conditions(date = Date(20260115)..Date(20260220))),
        )
        assertEquals(listOf(101L, 102L, 103L), found(Conditions(money = money("0.1")..money("30"))))
        assertTrue(found(Conditions()).isEmpty())
        assertTrue(found(Conditions(any = true)).isEmpty())
    }

    @Test
    fun limitsTheDisplayRange() {
        val list = sample()
        val count = { from: Int, to: Int -> position(list, Date(from)..Date(to)).count() }
        assertEquals(4, count(20260115, 20260220))
        assertEquals(0, count(20260116, 20260219))
        assertEquals(5, count(20250101, 20271231))
        assertEquals(0, count(20260301, 20260101))
    }

    @Test
    fun sumsAreExact() {
        val list = sample()
        val sums = Sums.of(list)
        assertMoney("30.3", sums.expense)
        assertMoney("52969.7", sums.remain)
        val months = months(list)
        assertEquals(listOf(202601, 202602, 202603), months.map { it.yearMonth })
        assertEquals(listOf(0 until 2, 2 until 4, 4 until 5), months.map { it.range })
        listOf("0.1", "30.2", "0").zip(months).forEach { (e, m) -> assertMoney(e, m.sums.expense) }
        val types = byType(list)
        assertEquals(listOf("Salary", "Food", "Transport"), types.map { it.first })
        assertMoney("2999.7", types[1].second.remain)
    }

    @Test
    fun splitsTheRemainderOverTheDaysLeft() {
        val daily = { remain: String, today: Int, end: Int ->
            dailyRemain(money(remain), Date(today), Date(end))
        }
        assertMoney("33.333", daily("100", 20260228, 20260302))
        assertMoney("-66.667", daily("-200", 20260228, 20260302))
        assertMoney("100", daily("100", 20260301, 20260301))
        assertNull(daily("100", 20260302, 20260301))
        assertMoney("0.547", daily("400", 20240101, 20251231))
    }

    @Test
    fun sharesAreSortedByValue() {
        val view = { kind: Kind ->
            shares(sample(), kind).map { it.typeName to it.percent.toString() }
        }
        assertEquals(
            listOf("Transport" to "99.01", "Food" to "0.99", "Salary" to "0.00"),
            view(Kind.EXPENSE),
        )
        assertEquals("Salary" to "100.00", view(Kind.INCOME)[0])
        assertTrue(shares(emptyList(), Kind.INCOME).isEmpty())
        assertEquals("0.00", shares(sample().take(1), Kind.BUDGET)[0].percent.toString())
    }

    @Test
    fun exportsCsv() {
        val labels =
            CsvLabels(
                listOf("No.", "Date", "Type", "In/Exp", "Money", "Description", "Location"),
                listOf("Income", "Expense", "Budget"),
            )
        val list =
            listOf(
                Transaction(
                    7,
                    entry(20260301, "Food", Kind.EXPENSE, "1234.50", "say \"\u597d\",\nnext", ""),
                ),
            )
        val out = StringWriter()
        writeCsv(out, list, labels)
        assertEquals(
            "\uFEFFNo.,Date,Type,In/Exp,Money,Description,Location\r\n" +
                "7,2026-03-01,\"Food\",Expense,1234.5,\"say \"\"\u597d\"\",\nnext\",\"\"\r\n",
            out.toString(),
        )
    }

    /** The specification asks for hundreds of thousands of rows. Run by hand. */
    @Ignore("slow; run by hand")
    @Test
    fun handlesHundredsOfThousands() {
        val list =
            (0L until 500_000L).map {
                Transaction(
                    it,
                    entry(
                        20000101 + (it % 25).toInt() * 10000,
                        "Food",
                        Kind.EXPENSE,
                        "12.34",
                        "some text",
                        "Taipei",
                    ),
                )
            }
        fun time(name: String, block: () -> Unit) {
            val start = System.nanoTime()
            block()
            println("$name: ${(System.nanoTime() - start) / 1_000_000} ms")
        }
        val dir = folder()
        lateinit var file: File
        time("create") { file = dir.create("a.db", "", list) }
        time("probe") { probe(file) }
        lateinit var loaded: List<Transaction>
        time("load") { loaded = load(file) }
        assertEquals(list.size, loaded.size)
        time("sums") { months(loaded) }
        time("search") {
            assertEquals(list.size, search(loaded, Conditions(descript = "text")).size)
        }
        time("add") { withDb(file) { it.add(lunch(), go()) } }
        time("rename") { withDb(file) { it.renameType("Food", "Meals", false, go()) } }
        time("preview import") {
            assertEquals(Inserted(), withDb(file) { it.previewImport(emptyList(), list, go()) })
        }
        time("import again") { withDb(file) { it.import(emptyList(), list, go()) } }
        assertEquals(500_001, load(file).size)
    }
}
