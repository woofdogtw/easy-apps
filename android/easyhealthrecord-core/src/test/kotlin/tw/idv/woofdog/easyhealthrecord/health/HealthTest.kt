// Ported from rust/apps/easyhealthrecord/tests/health.rs, so both versions behave the same.
package tw.idv.woofdog.easyhealthrecord.health

import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import androidx.sqlite.execSQL
import java.io.File
import java.io.StringWriter
import java.math.BigDecimal
import java.nio.file.Files
import java.time.LocalTime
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

private val KIND = Kind.PRESSURE

private fun number(s: String) = BigDecimal(s)

/** [time] is `YYYYMMDDhhmm`. */
private fun entry(time: Long, values: List<String>, comment: String) =
    Entry(Moment(time * 100), values.map(::number), Meal.NORMAL, comment)

/** Enough for the tests of one kind. */
private fun pressure() = entry(202603010730, listOf("120", "80", "65"), "Morning")

private fun glucose(time: Long, value: String, meal: Meal) =
    entry(time, listOf(value), "").copy(meal = meal)

private fun numbered(first: Long, entries: List<Entry>) = entries.mapIndexed { i, e ->
    Record(first + i, e)
}

private fun only(list: List<Record>) = Records().with(KIND, list)

private fun sample(): Records =
    only(
            numbered(
                100,
                listOf(
                    entry(202601150700, listOf("121", "79", "60"), ""),
                    entry(202601152100, listOf("135", "88", "0"), "After running"),
                    entry(202602200715, listOf("118", "76", "62"), ""),
                    entry(202602202359, listOf("125", "82", "71"), ""),
                    pressure(),
                ),
            ),
        )
        .with(
            Kind.WEIGHT,
            numbered(
                100,
                listOf(
                    entry(
                            202601150700,
                            listOf("70.5", "22.1", "8", "23.4", "84.5", "2.9", "51.2", "55.3"),
                            "Full",
                        )
                        .let { it.copy(values = it.values + number("1580") + number("38")) },
                    entry(202602200700, listOf("69.85") + List(9) { "0" }, ""),
                ),
            ),
        )
        .with(
            Kind.GLUCOSE,
            numbered(
                100,
                listOf(
                    glucose(202601150700, "92", Meal.BEFORE),
                    glucose(202601150930, "131", Meal.AFTER),
                    glucose(202602201500, "5.6", Meal.NORMAL),
                ),
            ),
        )

private fun go() = Cancel()

/** The tables as the Qt and WinRT versions make them. */
private const val OTHER =
    """
CREATE TABLE db_info ('name' TEXT NOT NULL,'version' INTEGER NOT NULL,
'descript' TEXT,'last_modify' INTEGER NOT NULL);
CREATE UNIQUE INDEX db_info_idx_name ON db_info (name);
CREATE TABLE db_body_weight ('id' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'weight' REAL NOT NULL,'fat' REAL NOT NULL,'int_fat' REAL NOT NULL,'bmi' REAL NOT NULL,
'wc' REAL NOT NULL,'bone' REAL NOT NULL,'muscle' REAL NOT NULL,'water' REAL NOT NULL,
'metabolic' INTEGER NOT NULL,'age' INTEGER NOT NULL,'comment' TEXT,PRIMARY KEY(id));
CREATE TABLE db_blood_pressure ('id' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'systolic' INTEGER NOT NULL,'diastolic' INTEGER NOT NULL,'pulse' INTEGER NOT NULL,
'comment' TEXT,PRIMARY KEY(id));
CREATE TABLE db_blood_glucose ('id' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'glucose' REAL NOT NULL,'meal' INTEGER NOT NULL,'comment' TEXT,PRIMARY KEY(id));
INSERT INTO db_info (name, version, last_modify) VALUES ('Easy Health Record', 2, 5);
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

/** A plain connection, like another program or another version. */
private fun raw(file: File) = BundledSQLiteDriver().open(file.path)

private fun field(kind: Kind, name: String) = kind.fields.first { it.name == name }

class HealthTest {
    private val root: File = Files.createTempDirectory("health").toFile()

    @After fun clean() = root.deleteRecursively().let {}

    private fun folder(): File = Files.createTempDirectory(root.toPath(), "f").toFile()

    private fun File.create(name: String, descript: String, records: Records): File {
        val file = File(this, name)
        create(file, descript, records, go())
        return file
    }

    /** Created with plain SQL, like files of the other versions. */
    private fun File.sql(name: String, sql: String): File {
        val file = File(this, name)
        raw(file).use { conn ->
            // A statement that is only a comment cannot be run.
            sql.split(";")
                .map { it.trim() }
                .filter { it.isNotEmpty() && !it.startsWith("--") }
                .forEach(conn::execSQL)
        }
        return file
    }

    private fun File.fileNames() = list()!!.sorted()

    private fun open(file: File) = Database.open(file)

    private fun load(file: File) = open(file).use { it.all(go()) }

    private fun lastModify(file: File) = probe(file)!!.lastModify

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
        assertEquals(listOf("a.db"), dir.fileNames())
    }

    @Test
    fun anEmptyDatabaseIsNeverNewerThanTheRemote() {
        val dir = folder()
        val file = dir.create("a.db", "", Records())
        assertEquals(0L, lastModify(file))
        open(file).use { it.setDescript("Notes", go()) }
        assertTrue(lastModify(file) > 1_700_000_000)
    }

    @Test
    fun createNeverOverwrites() {
        val dir = folder()
        val file = dir.create("a.db", "", sample())
        assertFails<HealthException.FileExists> { create(file, "", Records(), go()) }
        assertEquals(sample(), load(file))
        assertEquals(listOf("a.db"), dir.fileNames())
    }

    @Test
    fun cancelledCreateLeavesNothing() {
        val dir = folder()
        val cancel = go()
        assertFails<HealthException.Cancelled> {
            create(File(dir, "a.db"), "", sample(), cancel) { cancel.cancel() }
        }
        assertTrue(dir.fileNames().isEmpty())
    }

    @Test
    fun readsFilesFromTheOtherVersions() {
        val dir = folder()
        val file =
            dir.sql(
                "q.db",
                OTHER +
                    "INSERT INTO db_body_weight VALUES " +
                    "(7, 20240229203015, 70.1, 0, 0, 0, 84, 0, 0, 0, 1580, 0, NULL);" +
                    "INSERT INTO db_blood_glucose VALUES (7, 20240229203000, 92, 1, 'x');",
            )
        assertEquals("", probe(file)!!.descript)
        val records = load(file)
        val values = listOf("70.1", "0", "0", "0", "84", "0", "0", "0", "1580", "0")
        val weight =
            entry(202402292030, values, "").let { it.copy(time = Moment(it.time.value + 15)) }
        assertEquals(numbered(7, listOf(weight)), records[Kind.WEIGHT])
        val expected = glucose(202402292030, "92", Meal.BEFORE).copy(comment = "x")
        assertEquals(numbered(7, listOf(expected)), records[Kind.GLUCOSE])
        open(file).use { it.add(KIND, pressure(), go()) }
        assertEquals(3, load(file).count)
    }

    @Test
    fun integersStayIntegers() {
        val dir = folder()
        val file = dir.create("a.db", "", sample())
        raw(file).use { conn ->
            for ((sql, expected) in
                listOf(
                    "SELECT typeof(systolic) FROM db_blood_pressure" to "integer",
                    "SELECT typeof(metabolic) FROM db_body_weight" to "integer",
                    "SELECT typeof(weight) FROM db_body_weight" to "real",
                    "SELECT typeof(glucose) FROM db_blood_glucose" to "real",
                )) {
                val found =
                    conn.prepare(sql).use {
                        it.step()
                        it.getText(0)
                    }
                assertEquals(sql, expected, found)
            }
        }
    }

    @Test
    fun sortsByTimeThenNumber() {
        val dir = folder()
        val list = sample()[KIND].toMutableList()
        list[1] = list[1].copy(entry = list[1].entry.copy(time = list[0].entry.time))
        list.reverse()
        list[0] = list[0].copy(id = 99)
        val file = dir.create("a.db", "", only(list))
        assertEquals(listOf(100L, 101, 102, 103, 99), load(file)[KIND].map { it.id })
    }

    @Test
    fun rejectsOtherFiles() {
        val dir = folder()
        File(dir, "text.db").writeText("hello, this is not a database".repeat(100))
        File(dir, "empty.db").writeText("")
        dir.sql("other.db", "CREATE TABLE t (x)")
        dir.sql("eca.db", OTHER.replace("Easy Health Record", "Easy Cash Account"))
        dir.sql("norow.db", OTHER.replace("INSERT", "-- "))
        for (name in listOf("text.db", "empty.db", "other.db", "eca.db", "norow.db")) {
            assertNull(name, probe(File(dir, name)))
            assertFails<HealthException.NotOurs>(name) { Database.open(File(dir, name)) }
        }
        assertFails<HealthException>("missing") { probe(File(dir, "missing.db")) }
        assertFalse(File(dir, "missing.db").exists())
    }

    @Test
    fun newerVersionsAreListedButNotOpened() {
        val dir = folder()
        val file =
            dir.sql(
                "new.db",
                "CREATE TABLE db_info (name TEXT, version INTEGER);" +
                    "INSERT INTO db_info VALUES ('Easy Health Record', 3);",
            )
        assertEquals(Access.TOO_NEW, probe(file)!!.access)
        assertEquals(3L, assertFails<HealthException.TooNew> { Database.open(file) }.version)
    }

    @Test
    fun oldVersionsAreReadOnlyAndCanBeSavedAsVersion2() {
        val dir = folder()
        val file =
            dir.sql(
                "old.db",
                OTHER.replace("', 2, 5)", "', 1, 5)").replace("'wc' REAL NOT NULL,", "") +
                    "INSERT INTO db_body_weight VALUES " +
                    "(7, 20130501221500, 70.5, 20, 0, 0, 0, 0, 0, 0, 0, 'x');" +
                    "INSERT INTO db_blood_pressure VALUES (7, 20130501221500, 120, 80, 0, NULL);",
            )
        val before = file.readBytes()
        val records =
            open(file).use { database ->
                assertEquals(Access.READ_ONLY, database.info.access)
                assertFails<HealthException.ReadOnly> { database.add(KIND, pressure(), go()) }
                assertFails<HealthException.ReadOnly> { database.delete(KIND, 7, go()) }
                assertFails<HealthException.ReadOnly> { database.setDescript("New", go()) }
                database.all(go())
            }
        val values = listOf("70.5", "20", "0", "0", "0", "0", "0", "0", "0", "0")
        assertEquals(numbered(7, listOf(entry(201305012215, values, "x"))), records[Kind.WEIGHT])

        val new = dir.create("new.db", "Future", records)
        assertEquals(records, load(new))
        assertEquals(Access.READ_WRITE, open(new).use { it.info.access })
        assertArrayEquals(before, file.readBytes())
    }

    @Test
    fun readingDoesNotChangeTheFile() {
        val dir = folder()
        val plain = dir.create("a.db", "", sample())
        val wal = dir.create("wal.db", "", sample())
        raw(wal).use { conn -> conn.prepare("PRAGMA journal_mode = wal").use { it.step() } }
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
        raw(file).use { conn ->
            // Copying the file and its journal during a write is like losing power at that moment.
            conn.execSQL("PRAGMA cache_size = 1")
            conn.execSQL("BEGIN")
            conn.execSQL("DELETE FROM db_blood_pressure")
            for (i in 1000 until 4000) {
                conn.execSQL("INSERT INTO db_blood_glucose VALUES ($i, 20260101000000, 5, 0, '')")
            }
            file.copyTo(File(other, "a.db"))
            File(dir, "a.db-journal").copyTo(File(other, "a.db-journal"))
            conn.execSQL("ROLLBACK")
        }
        assertTrue(probe(File(other, "a.db")) != null)
        assertEquals(sample(), load(File(other, "a.db")))
        assertEquals(listOf("a.db"), other.fileNames())
    }

    @Test
    fun reportsDamagedRecords() {
        for (values in
            listOf(
                "(7, 20240101080000, 5, 9, '')",
                "(7, 20240101080000, 'abc', 1, '')",
                "(7, 20240101080000, 1e300, 1, '')",
                "(7, 'abc', 5, 1, '')",
                "(7, 20240101, 5, 1, '')",
            )) {
            val file = folder().sql("a.db", "$OTHER INSERT INTO db_blood_glucose VALUES $values;")
            val e = assertFails<HealthException.BadRecord>(values) { load(file) }
            assertEquals(values, 7L, e.id)
        }
    }

    @Test
    fun loadingReportsProgressAndCanBeCancelled() {
        val dir = folder()
        val records =
            only(numbered(0, List(2500) { pressure() })).with(Kind.WEIGHT, sample()[Kind.WEIGHT])
        val file = dir.create("a.db", "", records)
        val seen = mutableListOf<Int>()
        open(file).use { it.all(go()) { n -> seen.add(n) } }
        assertEquals(listOf(2, 1002, 2002, 2502, 2502), seen)
        val cancel = go()
        assertFails<HealthException.Cancelled> {
            open(file).use { it.all(cancel) { cancel.cancel() } }
        }
    }

    // Changes

    @Test
    fun addsUpdatesAndDeletes() {
        val dir = folder()
        for (kind in Kind.entries) {
            val file = dir.create("${kind.key}.db", "", Records())
            val (first, second) = sample()[kind].take(2).map { it.entry }
            val id = open(file).use { it.add(kind, first, go()) }
            assertTrue(id > 1_700_000_000)
            assertEquals(numbered(id, listOf(first)), load(file)[kind])
            assertEquals(1, load(file).count)

            val changed = second.copy(comment = "it's \"quoted\"")
            open(file).use { it.update(kind, id, changed, go()) }
            assertEquals(numbered(id, listOf(changed)), load(file)[kind])

            open(file).use { it.delete(kind, id, go()) }
            assertEquals(0, load(file).count)
            open(file).use { database ->
                assertFails<HealthException.NotFound> { database.delete(kind, id, go()) }
                assertFails<HealthException.NotFound> { database.update(kind, id, first, go()) }
            }
        }
    }

    @Test
    fun kindsHaveNumbersOfTheirOwn() {
        val file = folder().create("a.db", "", sample())
        open(file).use { it.delete(KIND, 100, go()) }
        val records = load(file)
        assertEquals(4, records[KIND].size)
        assertEquals(sample()[Kind.WEIGHT], records[Kind.WEIGHT])
        assertEquals(sample()[Kind.GLUCOSE], records[Kind.GLUCOSE])
    }

    @Test
    fun numbersNeverCollide() {
        val file = folder().create("a.db", "", Records())
        val numbers = open(file).use { db -> List(5) { db.add(KIND, pressure(), go()) } }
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
        fun check(block: () -> Unit) {
            block()
            expected++
            assertEquals(expected, lastModify(file))
        }
        open(file).use { database ->
            check { database.add(KIND, pressure(), go()) }
            check { database.update(KIND, 100, pressure(), go()) }
            check { database.delete(KIND, 100, go()) }
            check { database.setDescript("Notes", go()) }
        }
    }

    @Test
    fun failuresAndNoOpsKeepLastModify() {
        val file = folder().create("a.db", "", sample())
        val before = file.readBytes()
        open(file).use { database ->
            assertFails<HealthException> { database.delete(KIND, 1, go()) }
            assertEquals(Inserted(), database.import(sample(), go()))
        }
        assertArrayEquals(before, file.readBytes())
    }

    @Test
    fun longDecimalsFromOtherVersionsSurviveAnUpdate() {
        val file =
            folder()
                .sql(
                    "a.db",
                    "$OTHER INSERT INTO db_blood_glucose " +
                        "VALUES (7, 20240101080000, 5.555555555555555, 1, '');",
                )
        val record = load(file)[Kind.GLUCOSE][0]
        assertEquals("5.56", Numbers.plain(record.entry.values[0]))
        open(file).use {
            it.update(Kind.GLUCOSE, 7, record.entry.copy(comment = "changed text"), go())
        }
        val stored =
            raw(file).use { conn ->
                conn.prepare("SELECT glucose FROM db_blood_glucose").use {
                    it.step()
                    it.getDouble(0)
                }
            }
        assertEquals(5.555555555555555, stored, 0.0)
    }

    @Test
    fun aCancelledWriteChangesNothing() {
        val file = folder().create("a.db", "", sample())
        val before = file.readBytes()
        val cancel = go().apply { cancel() }
        assertFails<HealthException.Cancelled> {
            open(file).use { it.add(KIND, pressure(), cancel) }
        }
        val more = only(numbered(1000, List(3000) { pressure() }))
        val next = go()
        assertFails<HealthException.Cancelled> {
            open(file).use { db -> db.import(more, next) { if (it > 0) next.cancel() } }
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
                result =
                    runCatching { open(file).use { it.add(KIND, pressure(), cancel) } }
                        .exceptionOrNull()
            }
            Thread.sleep(300)
            cancel.cancel()
            waiting.join()
            assertTrue("$result", result is HealthException.Cancelled)
            assertTrue((System.nanoTime() - start) / 1_000_000 < 2000)

            // It goes on by itself once the lock is released.
            var added: Result<Long>? = null
            val again = thread {
                added = runCatching { open(file).use { it.add(KIND, pressure(), go()) } }
            }
            Thread.sleep(300)
            other.execSQL("ROLLBACK")
            again.join()
            added!!.getOrThrow()
        }
        assertEquals(6, load(file)[KIND].size)
    }

    @Test
    fun importSkipsExistingNumbersWithoutComparing() {
        val file = folder().create("a.db", "", sample())
        val incoming =
            only(numbered(104, listOf(pressure(), pressure())))
                .with(Kind.WEIGHT, numbered(500, listOf(sample()[Kind.WEIGHT][0].entry)))
        val preview = { open(file).use { it.previewImport(incoming, go()) } }
        val expected = Inserted().with(KIND, 1).with(Kind.WEIGHT, 1)
        assertEquals(expected, preview())
        assertEquals("the preview changes nothing", sample(), load(file))
        val result = open(file).use { it.import(incoming, go()) }
        assertEquals(expected to 2, result to result.total)
        assertEquals(Inserted(), preview())
        val records = load(file)
        assertEquals(sample().count + 2, records.count)
        assertEquals(sample()[KIND][0], records[KIND][0])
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
                assertFails<HealthException.FileName>(name) { fileName(name) }.error,
            )
        }
        assertEquals(
            NameError.TOO_LONG,
            assertFails<HealthException.FileName> { fileName("\u9577".repeat(100)) }.error,
        )
    }

    @Test
    fun listsDatabases() {
        val dir = folder()
        dir.create("b.db", "Two", Records())
        dir.create("A.db", "One", sample())
        dir.create(".hidden.db", "", Records())
        dir.sql("other.db", "CREATE TABLE t (x)")
        File(dir, "note.txt").writeText("")
        // A valid header with damaged content.
        val broken = File(dir, "A.db").readBytes()
        broken.fill(0xff.toByte(), 100)
        File(dir, "broken.db").writeBytes(broken)

        val seen = mutableListOf<Pair<Int, Int>>()
        val listing = list(dir) { n, total -> seen.add(n to total) }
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
        dir.create("b.db", "", Records())
        assertFails<HealthException.FileExists> { rename(file, "B.db") }
        file = rename(file, "A.db")
        file = rename(file, "c.db")
        assertEquals(sample(), load(file))
        assertEquals(listOf("b.db", "c.db"), dir.fileNames())
        File(dir, "c.db-journal").writeText("")
        delete(file)
        assertEquals(listOf("b.db"), dir.fileNames())
        assertFails<HealthException> { delete(file) }
    }

    @Test
    fun copiesWithoutChangingAByte() {
        val dir = folder()
        val backup = folder()
        val file = dir.create("a.db", "", sample())
        val to = File(backup, "a.db")
        copy(file, to, overwrite = false)
        assertArrayEquals(file.readBytes(), to.readBytes())

        open(file).use { it.delete(KIND, 100, go()) }
        assertFails<HealthException.FileExists> { copy(file, to, overwrite = false) }
        assertEquals(5, load(to)[KIND].size)
        copy(file, to, overwrite = true)
        assertEquals(4, load(to)[KIND].size)

        assertFails<HealthException.SameFile> { copy(file, file, overwrite = true) }
        val other = dir.sql("other.db", "CREATE TABLE t (x)")
        assertFails<HealthException.NotOurs> { copy(other, to, overwrite = true) }
        assertEquals(4, load(to)[KIND].size)
        assertEquals(listOf("a.db"), backup.fileNames())
    }

    // Values

    @Test
    fun parsesNumbers() {
        val (weight, fat) = field(Kind.WEIGHT, "weight") to field(Kind.WEIGHT, "fat")
        val (age, pulse) = field(Kind.WEIGHT, "age") to field(KIND, "pulse")
        for ((input, f, expected) in
            listOf(
                Triple("70", weight, "70"),
                Triple(" 70.25 ", weight, "70.25"),
                Triple("999999.99", weight, "999999.99"),
                Triple("", fat, "0"),
                Triple("0", fat, "0"),
                Triple("", pulse, "0"),
                Triple("38", age, "38"),
            )) {
            val value = Numbers.parse(input, f).value
            assertTrue("$input: $value", value != null && value.compareTo(number(expected)) == 0)
        }
        for ((input, f, error) in
            listOf(
                Triple(" ", weight, NumberError.MISSING),
                Triple("0.00", weight, NumberError.MISSING),
                Triple("", field(KIND, "diastolic"), NumberError.MISSING),
                Triple("abc", weight, NumberError.NOT_NUMBER),
                Triple("-5", weight, NumberError.NOT_NUMBER),
                Triple("1,000", weight, NumberError.NOT_NUMBER),
                Triple(".5", weight, NumberError.NOT_NUMBER),
                Triple("5.", weight, NumberError.NOT_NUMBER),
                Triple("1e3", weight, NumberError.NOT_NUMBER),
                Triple("\uff11\uff12", weight, NumberError.NOT_NUMBER),
                Triple("70.255", weight, NumberError.TOO_MANY_DECIMALS),
                Triple("1234567", weight, NumberError.TOO_MANY_DIGITS),
                Triple("38.5", age, NumberError.NOT_INTEGER),
            )) {
            assertEquals(input, error, Numbers.parse(input, f).error)
        }
    }

    @Test
    fun showsNumbers() {
        for ((value, plain) in
            listOf("0" to "", "70.50" to "70.5", "5.555" to "5.56", "120" to "120")) {
            assertEquals(plain, Numbers.plain(number(value)))
        }
        val decimals = { list: List<String> -> Numbers.decimals(list.map(::number)) }
        assertEquals(0, decimals(emptyList()))
        assertEquals(1, decimals(listOf("70", "70.50")))
        assertEquals(2, decimals(listOf("70", "70.123", "1")))
        assertEquals("70.0", Numbers.fixed(number("70"), 1))
        assertEquals("70.26", Numbers.fixed(number("70.255"), 2))
    }

    @Test
    fun timesHave24Hours() {
        val evening = Moment.of(Date(20261220), 20, 5)
        assertEquals(20_261_220_200_500L, evening.value)
        assertEquals("2026-12-20 20:05", evening.toString())
        assertEquals(Date(20261220), evening.date)
        assertEquals(LocalTime.of(20, 5), evening.time())
        assertEquals(LocalTime.MIDNIGHT, Moment(20_261_220_996_100).time())
        val next = Moment.of(Date(20261221), 0, 5)
        assertEquals(240L, next.minutes()!! - evening.minutes()!!)
        assertEquals(Date(20261221), Date.fromMinutes(next.minutes()!!))
        assertEquals(Date(19691231), Date.fromMinutes(-1))
        assertNull(Moment.fromDb(0))
        assertNull(Moment.fromDb(Long.MAX_VALUE))
    }

    // Statistics and export

    @Test
    fun theRangeIncludesAllOfItsLastDay() {
        val list = sample()[KIND]
        val count = { from: Int, to: Int -> position(list, Date(from)..Date(to)).count() }
        assertEquals(4, count(20260115, 20260220))
        assertEquals(2, count(20260115, 20260115))
        assertEquals(0, count(20260116, 20260219))
        assertEquals(5, count(20250101, 20271231))
        assertEquals(0, count(20260301, 20260101))
    }

    @Test
    fun groupsByMonth() {
        val months = months(sample()[KIND])
        assertEquals(
            listOf(202601 to 0..1, 202602 to 2..3, 202603 to 4..4),
            months.map { it.yearMonth to it.range },
        )
        assertTrue(months(emptyList()).isEmpty())
    }

    @Test
    fun summarizesWhatWasMeasured() {
        fun view(kind: Kind) =
            summaries(kind, sample()[kind]).map { s ->
                Triple(
                    s.subject,
                    listOf(s.min, s.latest, s.max, s.average).map { it.toPlainString() },
                    s.points.size,
                )
            }
        val pulse = Subject.OfField(field(KIND, "pulse"))
        assertEquals(Triple(pulse, listOf("60", "65", "71", "64.50"), 4), view(KIND)[2])
        // The second weight has nothing else.
        val weight = view(Kind.WEIGHT)
        assertEquals(10, weight.size)
        val subject = Subject.OfField(field(Kind.WEIGHT, "weight"))
        assertEquals(Triple(subject, listOf("69.85", "69.85", "70.5", "70.18"), 2), weight[0])
        assertEquals(1, weight[1].third)
        assertEquals(Meal.entries.map { Subject.OfMeal(it) }, view(Kind.GLUCOSE).map { it.first })
        assertTrue(summaries(KIND, emptyList()).isEmpty())
    }

    @Test
    fun theLatestValuesSkipWhatWasNotMeasured() {
        val weight = latest(Kind.WEIGHT, sample()[Kind.WEIGHT])
        assertEquals(0, weight[0]!!.compareTo(number("69.85")))
        assertEquals(0, weight[1]!!.compareTo(number("22.1")))
        assertEquals(listOf(null, null, null), latest(KIND, emptyList()))
    }

    @Test
    fun exportsCsv() {
        fun labels(fields: List<String>) =
            CsvLabels("ID", "Date", fields, "Meal", listOf("Normal", "Before", "After"), "Comment")
        fun export(kind: Kind, entry: Entry, labels: CsvLabels) =
            StringWriter()
                .also { writeCsv(it, kind, numbered(7, listOf(entry)), labels) }
                .toString()
        assertEquals(
            "\uFEFFID,Date,Systolic,Diastolic,Pulse,Comment\r\n" +
                "7,2026-03-01 20:30,120,80,,\"say \"\"\u597d\"\",\nnext\"\r\n",
            export(
                KIND,
                entry(202603012030, listOf("120", "80", "0"), "say \"\u597d\",\nnext"),
                labels(listOf("Systolic", "Diastolic", "Pulse")),
            ),
        )
        assertEquals(
            "\uFEFFID,Date,Glucose,Meal,Comment\r\n7,2026-03-01 00:05,5.6,After,\"\"\r\n",
            export(
                Kind.GLUCOSE,
                glucose(202603010005, "5.60", Meal.AFTER),
                labels(listOf("Glucose")),
            ),
        )
    }

    /** Run by hand: remove @Ignore. */
    @Ignore("takes a while")
    @Test
    fun handlesAHundredThousand() {
        val records = only(numbered(0, List(100_000) { pressure() }))
        fun <T> time(name: String, block: () -> T): T {
            val start = System.nanoTime()
            return block().also { println("$name: ${(System.nanoTime() - start) / 1_000_000} ms") }
        }
        val file = time("create") { folder().create("a.db", "", records) }
        val loaded = time("load") { load(file) }
        assertEquals(records, loaded)
        time("statistics") { summaries(KIND, loaded[KIND]) }
        time("import again") { open(file).use { it.import(records, go()) } }
    }
}
