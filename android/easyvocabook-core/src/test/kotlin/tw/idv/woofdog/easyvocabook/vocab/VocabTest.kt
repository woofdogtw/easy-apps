// Ported from rust/apps/easyvocabook/tests/vocab.rs.
package tw.idv.woofdog.easyvocabook.vocab

import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import androidx.sqlite.execSQL
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.file.Files
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

internal fun entry(word: String, reading: String, cls: String, meanings: List<String>) =
    Entry(word = word, reading = reading, cls = cls, meanings = meanings)

internal fun form(label: String, value: String, reading: String) = Form(label, value, reading)

private fun verb(word: String, reading: String, kind: Transitivity, meanings: List<String>) =
    entry(word, reading, "verb", meanings).copy(transitivity = kind)

/** Answers at 08:00:00 of days from 2027-01-01 on; `1` is right. */
internal fun log(results: String): List<Answer> = results.mapIndexed { i, c ->
    Answer(
        Moment((20_270_101L + i) * 1_000_000 + 80_000),
        WORD,
        if (c == '1') Outcome.RIGHT else Outcome.WRONG,
    )
}

internal fun numbered(entries: List<Entry>): List<Word> = entries.mapIndexed { i, entry ->
    Word(1000L + i, entry, Moment(20_261_201_100_000 + i), 500)
}

/** "Open", "close" and more, in Latin letters. */
internal fun verbs(): List<Word> {
    val aku =
        verb("AKU", "aku", Transitivity.INTRANSITIVE, listOf("open", "be free"))
            .copy(
                forms = listOf(form("te_form", "AITE", "aite"), form(PAIR, "AKERU", "akeru")),
                group = VerbGroup.GODAN,
            )
    val akeru =
        verb("AKERU", "akeru", Transitivity.TRANSITIVE, listOf("open"))
            .copy(
                forms = listOf(form("te_form", "AKETE", "akete"), form(PAIR, "AKU", "aku")),
                sentences = listOf(Sentence("mado o akeru", "Open the window")),
                tags = listOf("Lesson 10", "Lesson 2"),
            )
    val taberu =
        verb("TABERU", "taberu", Transitivity.TRANSITIVE, listOf("eat"))
            .copy(
                forms = listOf(form("te_form", "TABETE", "tabete")),
                note = "Daily, \"often\"",
            )
    val kuu = verb("KUU", "kuu", Transitivity.TRANSITIVE, listOf("eat"))
    return numbered(
        listOf(aku, akeru, taberu, kuu, entry("AME", "ame", "noun", listOf("rain", "candy"))),
    )
}

/** A plain connection, like another program or another version. */
internal fun sql(file: File, sql: String) {
    BundledSQLiteDriver().open(file.path).use { conn ->
        sql.split(';').map { it.trim() }.filter { it.isNotEmpty() }.forEach { conn.execSQL(it) }
    }
}

internal class Fixture : AutoCloseable {
    val folder: File = Files.createTempDirectory("vocab").toFile()
    val cancel = Cancel()

    fun path(name: String) = File(folder, name)

    fun create(name: String, words: List<Word>): File {
        val path = path(name)
        create(path, Info.of(Language.JAPANESE, "Book"), words, cancel)
        return path
    }

    fun <T> open(name: String, block: (Database) -> T): T = Database.open(path(name)).use(block)

    fun words(name: String) = open(name) { it.words(cancel) }

    fun info(name: String) = open(name) { it.info }

    fun sql(name: String, sql: String) = sql(path(name), sql)

    fun count(name: String, table: String): Long =
        BundledSQLiteDriver().open(path(name).path).use { conn ->
            conn.prepare("SELECT COUNT(*) FROM $table").use {
                it.step()
                it.getLong(0)
            }
        }

    override fun close() {
        folder.deleteRecursively()
    }
}

private inline fun <reified E : Throwable> assertThrows(block: () -> Unit): E {
    try {
        block()
    } catch (e: Throwable) {
        if (e is E) return e
        throw AssertionError("expected ${E::class.simpleName}, got $e", e)
    }
    fail("expected ${E::class.simpleName}")
    throw IllegalStateException()
}

/** Like the tests of the desktop version, so that they pick the same. */
internal fun random(start: Long): Random {
    var seed = start
    return {
        seed = seed * 16807 % 2_147_483_647
        seed / 2_147_483_647.0
    }
}

class VocabTest {
    private val f = Fixture()

    @After fun clean() = f.close()

    // The database

    @Test
    fun keepsEverything() {
        val words = verbs().toMutableList()
        val answers = log("0110").toMutableList()
        answers[2] = answers[2].copy(outcome = Outcome.GAVE_UP)
        words[0] = words[0].copy(log = answers)
        f.create("a.db", words)
        assertEquals(words, f.words("a.db"))
        val info = f.info("a.db")
        assertEquals("Book" to Language.JAPANESE, info.descript to info.language)
        assertTrue(info.lastModify > 0 && info.lastModify == info.wordsModify)
        // A new book must not look newer than one on a server.
        f.create("empty.db", emptyList())
        val empty = f.info("empty.db")
        assertEquals(0L to 0L, empty.lastModify to empty.wordsModify)
        assertThrows<VocabException.FileExists> {
            create(f.path("a.db"), empty, emptyList(), f.cancel)
        }
    }

    @Test
    fun addsChangesAndDeletes() {
        f.create("a.db", emptyList())
        val messy =
            entry(" AME ", "", "noun", listOf("rain ", "", "rain", "candy"))
                .copy(
                    tags = listOf("a", " a", ""),
                    forms = listOf(form("te_form", " ", ""), form("own", "x", "")),
                )
        val first = f.open("a.db") { it.add(messy, f.cancel) }
        assertEquals("AME", first.entry.word)
        assertEquals(listOf("rain", "candy"), first.entry.meanings)
        assertEquals(listOf("a"), first.entry.tags)
        assertEquals(listOf(form("own", "x", "")), first.entry.forms)
        val second = f.open("a.db") { it.add(messy, f.cancel) }
        assertTrue(second.id > first.id)
        val before = f.info("a.db")
        val changed = verbs()[1].entry.copy(note = "New")
        val stored = f.open("a.db") { it.update(first.id, changed, f.cancel) }
        val words = f.words("a.db")
        assertEquals(stored to first.created, words[0].entry to words[0].created)
        assertEquals(second, words[1])
        // The times grow even within one second.
        val after = f.info("a.db")
        assertTrue(after.lastModify > before.lastModify && after.wordsModify > before.wordsModify)
        f.open("a.db") { it.record(first.id, listOf(WORD to Outcome.RIGHT), f.cancel) }
        f.open("a.db") { it.delete(first.id, f.cancel) }
        assertEquals(listOf(second), f.words("a.db"))
        for (table in listOf("word_forms", "sentences", "tags", "practice")) {
            val left = if (table == "word_forms" || table == "tags") 1L else 0L
            assertEquals(table, left, f.count("a.db", table))
        }
        assertThrows<VocabException.NotFound> { f.open("a.db") { it.delete(first.id, f.cancel) } }
    }

    @Test
    fun recordsAnswersWithoutTouchingTheWords() {
        f.create("a.db", verbs())
        val before = f.info("a.db")
        val items = listOf(WORD to Outcome.RIGHT, "te_form" to Outcome.WRONG)
        val first = f.open("a.db") { it.record(1000, items, f.cancel) }
        val second = f.open("a.db") { it.record(1000, items, f.cancel) }
        assertEquals(first[0].time, first[1].time)
        assertTrue(second[0].time > first[0].time)
        val word = f.words("a.db")[0]
        // Within one question, the order does not matter.
        assertEquals(4, word.log.size)
        assertTrue((first + second).all { it in word.log })
        assertEquals(2, questions(word))
        val after = f.info("a.db")
        assertEquals(before.wordsModify, after.wordsModify)
        assertTrue(after.lastModify > before.lastModify)
        f.open("a.db") { it.clearPractice(f.cancel) }
        val cleared = f.info("a.db")
        assertTrue(cleared.practiceClear >= second[0].time)
        assertEquals(before.wordsModify, cleared.wordsModify)
        assertEquals(0L, f.count("a.db", "practice"))
        // An answer in the same second must not count as cleared.
        val next = f.open("a.db") { it.record(1000, items, f.cancel) }
        assertTrue(next[0].time > cleared.practiceClear)
        assertThrows<VocabException.NotFound> { f.open("a.db") { it.record(1, items, f.cancel) } }
    }

    @Test
    fun recognizesFiles() {
        f.create("a.db", verbs())
        f.sql("a.db", "UPDATE db_info SET version = 2, language = 'xx'")
        val tooNew = assertThrows<VocabException.TooNew> { Database.open(f.path("a.db")) }
        assertEquals(2L, tooNew.version)
        assertEquals(2L, probe(f.path("a.db"))!!.version)
        f.create("b.db", emptyList())
        f.sql("b.db", "UPDATE db_info SET name = 'Easy Health Record'")
        assertNull(probe(f.path("b.db")))
        f.path("c.db").writeText("This is no database, but a long enough text.")
        assertNull(probe(f.path("c.db")))
        assertThrows<VocabException> { probe(f.path("d.db")) }
    }

    @Test
    fun cancellingLeavesNothingBehind() {
        f.create("a.db", verbs())
        val before = f.info("a.db")
        val cancel = Cancel()
        cancel.cancel()
        val info = Info.of(Language.JAPANESE, "")
        assertThrows<VocabException.Cancelled> { create(f.path("b.db"), info, verbs(), cancel) }
        assertThrows<VocabException.Cancelled> {
            f.open("a.db") { it.import(Language.JAPANESE, verbs(), true, cancel) }
        }
        assertEquals(before, f.info("a.db"))
        assertEquals(1, f.folder.listFiles()!!.size)
    }

    @Test
    fun importsNewWordsAndTheTagsOfKnownOnes() {
        val old = verbs()
        f.create("a.db", old.take(2))
        val words = verbs().toMutableList()
        words[1] =
            words[1].copy(
                entry = words[1].entry.copy(word = " akeru ", tags = listOf("Lesson 2", "Trip")),
                log = log("1"),
            )
        words[2] = words[2].copy(log = log("01"))
        val expected = Imported(added = 3, skipped = 2, tagged = 1)
        assertEquals(expected, f.open("a.db") { it.previewImport(words, f.cancel) })
        fun import(withLog: Boolean) =
            f.open("a.db") { it.import(Language.JAPANESE, words, withLog, f.cancel) }
        assertEquals(expected, import(true))
        val all = f.words("a.db")
        assertEquals(listOf("Lesson 10", "Lesson 2", "Trip"), all[1].entry.tags)
        assertTrue(all[1].log.isEmpty() && all[1].modified > old[1].modified)
        assertEquals(old[0], all[0])
        assertEquals(words[2].entry, all[2].entry)
        assertEquals(words[2].created to words[2].log, all[2].created to all[2].log)
        assertTrue(all[2].id != words[2].id)
        // Again: there is nothing new, so the book does not count as changed.
        val before = f.info("a.db")
        assertEquals(0, import(true).added)
        assertEquals(before, f.info("a.db"))
        assertThrows<VocabException.OtherLanguage> {
            f.open("a.db") { it.import(Language.ENGLISH, words, true, f.cancel) }
        }
        f.create("b.db", emptyList())
        f.open("b.db") { it.import(Language.JAPANESE, words, false, f.cancel) }
        assertEquals(0L, f.count("b.db", "practice"))
    }

    // Merging

    /** Two devices with the same words, and different answers after that. */
    private fun sides() {
        val words = verbs().toMutableList()
        words[0] = words[0].copy(log = log("01"))
        f.create("local.db", words)
        f.path("local.db").copyTo(f.path("remote.db"))
    }

    private fun answer(name: String, id: Long, time: Long) =
        f.sql(
            name,
            "INSERT INTO practice VALUES ($id, $time, 'word', 1);" +
                "UPDATE db_info SET last_modify = last_modify + 1",
        )

    private fun merge(words: Side, renew: Boolean): Merged {
        val out = f.path("out.db")
        out.delete()
        return merge(f.path("local.db"), f.path("remote.db"), out, words, renew)
    }

    private fun times(id: Long): List<Long> =
        f.words("out.db").firstOrNull { it.id == id }?.log?.map { it.time.value } ?: emptyList()

    @Test
    fun mergesTheAnswersOfBothSides() {
        sides()
        answer("local.db", 1000, 20_270_105_080_000)
        answer("remote.db", 1000, 20_270_106_080_000)
        answer("remote.db", 1001, 20_270_106_080_000)
        val merged = merge(Side.LOCAL, false)
        assertTrue(!merged.sameAsLocal && !merged.sameAsRemote)
        assertEquals(4, times(1000).size)
        assertEquals(1, times(1001).size)
        val local = f.info("local.db")
        val remote = f.info("remote.db")
        val out = f.info("out.db")
        assertTrue(out.lastModify > maxOf(local.lastModify, remote.lastModify))
        assertEquals(local.wordsModify, out.wordsModify)
        assertEquals(
            out.lastModify to out.wordsModify,
            merged.lastModify to merged.wordsModify,
        )
        // Merging again changes nothing any more.
        f.path("out.db").copyTo(f.path("local.db"), overwrite = true)
        val again = merge(Side.LOCAL, false)
        assertTrue(again.sameAsLocal && !again.sameAsRemote)
        assertEquals(out, f.info("out.db"))
    }

    @Test
    fun copiesASideThatHasEverything() {
        sides()
        answer("remote.db", 1000, 20_270_106_080_000)
        val merged = merge(Side.LOCAL, false)
        assertTrue(!merged.sameAsLocal && merged.sameAsRemote)
        assertEquals(f.info("remote.db"), f.info("out.db"))
        assertEquals(f.words("remote.db"), f.words("out.db"))
        // When older words win, both sides have to be written.
        val renewed = merge(Side.LOCAL, true)
        assertTrue(!renewed.sameAsLocal && !renewed.sameAsRemote)
        assertTrue(renewed.wordsModify > f.info("remote.db").wordsModify)
    }

    @Test
    fun answersOfDeletedWordsAreDropped() {
        sides()
        f.open("local.db") { it.delete(1001, f.cancel) }
        answer("remote.db", 1001, 20_270_106_080_000)
        answer("remote.db", 1002, 20_270_106_080_000)
        val merged = merge(Side.LOCAL, false)
        assertTrue(!merged.sameAsLocal && !merged.sameAsRemote)
        assertEquals(4, f.words("out.db").size)
        assertEquals(1, times(1002).size)
        assertEquals(3L, f.count("out.db", "practice"))
        // The other way round, the word stays with all its answers.
        merge(Side.REMOTE, false)
        assertEquals(1, times(1001).size)
    }

    @Test
    fun clearedAnswersDoNotComeBack() {
        sides()
        answer("remote.db", 1001, 20_270_103_080_000)
        f.sql(
            "local.db",
            "DELETE FROM practice;" +
                "UPDATE db_info SET practice_clear = 20270103120000, " +
                "last_modify = last_modify + 5",
        )
        for (words in Side.entries) {
            val merged = merge(words, false)
            assertTrue("$words", merged.sameAsLocal && !merged.sameAsRemote)
            assertEquals(0L, f.count("out.db", "practice"))
            assertEquals(Moment(20_270_103_120_000), f.info("out.db").practiceClear)
        }
        answer("remote.db", 1001, 20_270_104_080_000)
        merge(Side.REMOTE, false)
        assertEquals(listOf(20_270_104_080_000), times(1001))
    }

    @Test
    fun differentLanguagesAreDifferentBooks() {
        sides()
        f.sql("remote.db", "UPDATE db_info SET language = 'en'")
        assertThrows<VocabException.OtherLanguage> {
            merge(f.path("local.db"), f.path("remote.db"), f.path("out.db"), Side.LOCAL, false)
        }
        assertFalse(f.path("out.db").exists())
    }

    // Questions

    private fun write(meaning: String, hint: Transitivity?, extra: String?) =
        Task.Write(meaning, hint, extra)

    private fun reply(word: String, form: String) = Reply(word = word, form = form)

    /** The results in the order of the items: `1` is right, `0` wrong and `-` given up. */
    private fun grade(
        words: List<Word>,
        id: Int,
        task: Task,
        reply: Reply?,
    ): Pair<String, Verdict> {
        val verdict = grade(words, words[id], task, reply)
        val signs =
            verdict.items.joinToString("") {
                when (it.second) {
                    Outcome.RIGHT -> "1"
                    Outcome.WRONG -> "0"
                    Outcome.GAVE_UP -> "-"
                }
            }
        return signs to verdict
    }

    @Test
    fun gradesWhatWasWritten() {
        val words = verbs()
        var task: Task = write("eat", null, "te_form")
        for ((word, form, expected) in
            listOf(
                Triple("TABERU", "TABETE", "11"),
                Triple(" taberu\u3000", "tabete", "11"),
                Triple("taberu", "tabeta", "10"),
                Triple("nomu", "tabete", "01"),
                Triple("", "", "00"),
                // A synonym without this form.
                Triple("kuu", "anything", "11"),
            )) {
            val (result, verdict) = grade(words, 2, task, reply(word, form))
            assertEquals("$word $form", expected, result)
            assertEquals(expected == "11", verdict.isRight)
            assertEquals('0' in expected && '1' in expected, verdict.isPartlyRight)
            val (answer, synonym) = if (word == "kuu") 3 to 2 else 2 to 3
            assertEquals(words[answer].id, verdict.answer)
            assertEquals(listOf(words[synonym].id), verdict.synonyms)
        }
        val (result, verdict) = grade(words, 2, task, null)
        assertEquals("--", result)
        assertTrue(verdict.hasGivenUp && !verdict.isPartlyRight)
        // There is no other verb, so it must stay empty.
        task = write("eat", null, PAIR)
        assertEquals("11", grade(words, 2, task, reply("taberu", " ")).first)
        assertEquals("10", grade(words, 2, task, reply("taberu", "x")).first)
        task = write("eat", null, TYPE)
        val typed = reply("taberu", "").copy(transitivity = Transitivity.TRANSITIVE)
        assertEquals("11", grade(words, 2, task, typed).first)
        assertEquals("10", grade(words, 2, task, typed.copy(transitivity = null)).first)
    }

    @Test
    fun aHintExcludesTheOtherVerb() {
        val words = verbs()
        var task = write("open", Transitivity.TRANSITIVE, "te_form")
        var (result, verdict) = grade(words, 1, task, reply("aku", "akete"))
        assertEquals("01" to 1000L, result to verdict.other)
        assertEquals(1001L, verdict.answer)
        grade(words, 1, task, reply("akeru", "akete")).let { (r, v) ->
            assertEquals("11" to null, r to v.other)
        }
        // Without the hint, it would be a synonym with its own forms.
        task = write("open", null, "te_form")
        assertEquals("11", grade(words, 1, task, reply("aku", "aite")).first)
    }

    @Test
    fun gradesPairsAndChoices() {
        val words = verbs()
        assertEquals("1", grade(words, 0, Task.Pair, reply("", "akeru")).first)
        assertEquals("0", grade(words, 0, Task.Pair, reply("", "aku")).first)
        val (result, verdict) = grade(words, 0, Task.Pair, null)
        assertEquals("-" to PAIR, result to verdict.items[0].first)
        val task = Task.Choose(listOf("eat", "rain", "candy"))
        for ((chosen, expected) in
            listOf(setOf(1, 2) to "1", setOf(1) to "0", setOf(0, 1, 2) to "0")) {
            assertEquals(expected, grade(words, 4, task, Reply(chosen = chosen)).first)
        }
    }

    private fun questions(words: List<Word>, language: Language, kinds: Kinds): List<Question> {
        val random = random(42)
        val round = Round()
        return (0 until 600).mapNotNull {
            next(words, words, language, kinds, round, Date(20270110), random)?.also {
                round.note(it.id)
            }
        }
    }

    private val pairs = Kinds(write = false, choose = false, pair = true)

    @Test
    fun asksOnlyWhatTheWordHas() {
        val words = verbs()
        val all = questions(words, Language.JAPANESE, Kinds())
        assertEquals(600, all.size)
        val extras = IntArray(3)
        var pairCount = 0
        for (q in all) {
            assertEquals(Reason.NEW, q.reason)
            val entry = words[(q.id - 1000).toInt()].entry
            when (val task = q.task) {
                Task.Pair -> {
                    pairCount++
                    assertTrue(q.id <= 1001)
                }
                is Task.Choose -> {
                    assertTrue(entry.meanings.all { it in task.options })
                    assertEquals(entry.meanings.size + 3, task.options.size)
                }
                is Task.Write -> {
                    assertTrue(task.meaning in entry.meanings)
                    assertEquals(
                        entry.transitivity?.takeIf { task.meaning == "open" },
                        task.hint,
                    )
                    assertTrue(task.hint == null || task.extra != TYPE)
                    assertEquals(q.id == 1004L, task.extra == null)
                    assertTrue(task.extra != "te_form" || entry.form("te_form") != null)
                    listOf("te_form", PAIR, TYPE).forEachIndexed { i, item ->
                        if (task.extra == item) extras[i]++
                    }
                }
            }
        }
        assertTrue("$pairCount ${extras.toList()}", pairCount > 40 && extras.all { it > 20 })
        assertTrue(questions(words, Language.JAPANESE, pairs).all { it.task == Task.Pair })
        assertTrue(questions(words.drop(2), Language.JAPANESE, pairs).isEmpty())
        // English has no such pairs.
        val english = questions(words, Language.ENGLISH, pairs)
        assertEquals(600, english.size)
        assertTrue(english.all { it.task != Task.Pair })
        assertEquals(2, QuizKind.of(Language.OTHER).size)
    }

    // Conjugation

    @Test
    fun suggestsJapaneseForms() {
        var count = 0
        val text = javaClass.getResource("/conjugation.txt")!!.readText()
        for (line in text.lines().filter { !it.startsWith('#') && it.isNotEmpty() }) {
            val (word, forms) = line.split(':', limit = 2)
            val (spelling, reading, group) = word.split(',').also { assertEquals(line, 3, it.size) }
            val (values, readings) = forms.split('/', limit = 2)
            val cls = if (VerbGroup.fromKey(group) != null) "verb" else group
            val entry =
                entry(spelling, reading, cls, emptyList()).copy(group = VerbGroup.fromKey(group))
            val found = suggest(entry)
            val expectedReadings = readings.split(',')
            for ((i, pair) in Language.JAPANESE.forms(cls).zip(values.split(',')).withIndex()) {
                val (label, value) = pair
                val suggestion = found.firstOrNull { it.label == label }
                assertEquals(line, value, suggestion?.value ?: "")
                assertEquals(line, expectedReadings.getOrElse(i) { "" }, suggestion?.reading ?: "")
            }
            count++
        }
        assertEquals(26, count)
    }

    // The list

    private fun names(groups: List<Pair<Group, List<Word>>>): List<String> =
        groups.map { (_, words) ->
            words.joinToString(" ") { it.entry.word }
        }

    private fun initials(
        language: Language,
        words: List<Pair<String, String>>,
    ): Pair<List<String?>, List<String>> {
        val numbered = numbered(words.map { (w, r) -> entry(w, r, "noun", listOf("x")) })
        val groups = arrange(numbered, language, SortBy.WORD, false)
        return groups.map { (it.first as Group.Initial).letter } to names(groups)
    }

    @Test
    fun sortsByWord() {
        var (heads, words) =
            initials(
                Language.ENGLISH,
                listOf("run" to "", "Apple" to "", "7up" to "", "ant" to "", "Run" to ""),
            )
        assertEquals(listOf("A", "R", null), heads)
        assertEquals(listOf("ant Apple", "run Run", "7up"), words)
        // ka, ga, ki, small tsu before tsu, n, and a word that has no reading.
        initials(
                Language.JAPANESE,
                listOf(
                    "ki" to "\u304d",
                    "gasa" to "\u304c\u3055",
                    "kasa" to "\u30ab\u30b5",
                    "kasu" to "\u304b\u3059",
                    "n" to "\u3093",
                    "do" to "\u3069",
                    "\u96e8" to "",
                ),
            )
            .let { (h, w) ->
                assertEquals(listOf("\u304b", "\u305f", "\u308f"), h.take(3))
                assertNull(h[3])
                assertEquals("kasa gasa kasu ki", w[0])
            }
        initials(
                Language.OTHER,
                listOf(
                    "\u00c9lan" to "",
                    "eta" to "",
                    "\ub098\ubb34" to "",
                    "\uac00\ub2e4" to "",
                    "\uac01" to "",
                ),
            )
            .let { (h, w) ->
                assertEquals(listOf("E", "\u3131", "\u3134"), h)
                assertEquals(listOf("\u00c9lan eta", "\uac00\ub2e4 \uac01"), w.take(2))
            }
    }

    @Test
    fun sortsByOtherColumns() {
        val words = verbs().toMutableList()
        words[0] = words[0].copy(log = log("0"))
        words[1] = words[1].copy(log = log("1"))
        words[2] = words[2].copy(log = log("1111"))
        words[4] = words[4].copy(created = Moment(20_270_102_000_000))
        fun arrange(by: SortBy, down: Boolean) = arrange(words, Language.JAPANESE, by, down)
        val classes = arrange(SortBy.CLASS, false)
        assertEquals(listOf("AKU", "AKERU KUU TABERU", "AME"), names(classes))
        assertEquals(Group.OfClass(WordClass.Verb(Transitivity.INTRANSITIVE)), classes[0].first)
        assertEquals(Group.OfClass(WordClass.Other("noun")), classes[2].first)
        val skills = arrange(SortBy.SKILL, false)
        assertEquals(listOf("AME KUU", "AKU", "AKERU", "TABERU"), names(skills))
        assertEquals(Band.entries.map { Group.OfBand(it) }, skills.map { it.first })
        assertEquals(
            listOf("TABERU", "AKERU", "AKU", "AME KUU"),
            names(arrange(SortBy.SKILL, true)),
        )
        val months = arrange(SortBy.CREATED, true)
        assertEquals(listOf("AME", "KUU TABERU AKERU AKU"), names(months))
        assertEquals(Group.Month(202701), months[0].first)
    }

    @Test
    fun filtersAndSearches() {
        val words = verbs().toMutableList()
        words[0] = words[0].copy(log = log("0"))
        words[2] = words[2].copy(log = log("1111"))
        fun filter(text: String): List<Long> {
            val needle = Needle(text)
            return words.filter { needle.matches(it) }.map { it.id - 1000 }
        }
        assertEquals(listOf(0L, 1, 2, 3, 4), filter(" "))
        assertEquals(listOf(1L), filter("AKETE"))
        assertEquals(listOf(1L), filter("lesson 1"))
        assertEquals(listOf(2L, 3), filter("eat"))
        // The quick filter does not look at sentences and notes.
        assertTrue(filter("window").isEmpty())
        fun search(search: Search) =
            words.filter { search.matches(it, Date(20270105)) }.map { it.id - 1000 }
        fun content(text: String) = Search(content = Needle(text))
        assertEquals(listOf(1L), search(content("window")))
        assertEquals(listOf(2L), search(content("often")))
        fun condition(c: Condition) = Search(condition = c)
        assertEquals(listOf(1L, 3, 4), search(condition(Condition.NEW)))
        assertEquals(listOf(0L), search(condition(Condition.WEAK)))
        assertEquals(listOf(0L), search(condition(Condition.DUE)))
        val both = Search(classes = listOf("noun"), tags = listOf("Lesson 2"))
        assertTrue(search(both).isEmpty())
        assertEquals(listOf(1L, 4), search(both.copy(any = true)))
        val created = Search(created = Date(20261201) to Date(20261201))
        assertEquals(5, search(created).size)
    }

    @Test
    fun suggestsTags() {
        val words = verbs().toMutableList()
        words[4] = words[4].copy(entry = words[4].entry.copy(tags = listOf("Lesson 10", "Trip")))
        assertEquals(listOf("Lesson 2", "Lesson 10", "Trip"), tags(words))
        assertEquals(listOf("Lesson 10", "Trip", "Lesson 2"), suggestTags(words, emptyList(), ""))
        assertEquals(listOf("Lesson 10", "Lesson 2"), suggestTags(words, listOf("Trip"), "LESS"))
        assertEquals(listOf("a", "b"), splitTags(" a,b\u3001\uff0ca "))
    }

    @Test
    fun summarizes() {
        val words = verbs().toMutableList()
        words[0] = words[0].copy(log = log("0"))
        words[1] = words[1].copy(log = log("1"))
        words[2] = words[2].copy(log = log("0"))
        val (all, classes) = summarize(words, Language.JAPANESE, Date(20270102))
        assertEquals(Triple(5, 3, 2), Triple(all.words, all.practiced, all.due))
        assertEquals(2.0 / 9.0, all.skill()!!, 1e-9)
        assertEquals(3, classes.size)
        assertEquals(3 to 1, classes[1].second.words to classes[1].second.due)
        assertNull(classes[2].second.skill())
        assertEquals(listOf(1000L, 1002), weakest(words).map { it.first.id })
    }

    @Test
    fun exportsCsv() {
        val words = verbs().toMutableList()
        words[1] = words[1].copy(log = log("1"))
        val header = (0 until COLUMNS).map { "h$it" }
        val out = ByteArrayOutputStream()
        writeCsv(out, words.subList(1, 3), header) { "<$it>" }
        val lines = out.toString(Charsets.UTF_8).split("\r\n")
        assertTrue(lines[0].startsWith("\uFEFF\"h0\",\"h1\"") && lines[0].endsWith("\"h12\""))
        val expected =
            listOf(
                "AKERU",
                "akeru",
                "<verb>",
                "<transitive>",
                "",
                "open",
                "<te_form>: AKETE (akete)\n<transitive_pair>: AKU (aku)",
                "mado o akeru (Open the window)",
                "",
                "Lesson 10\nLesson 2",
                "2026-12-01",
                "1",
                "67%",
            )
        assertEquals(expected.joinToString(",") { "\"$it\"" }, lines[1])
        assertTrue(lines[2].contains("\"Daily, \"\"often\"\"\"") && lines[2].endsWith("\"0\",\"\""))
        assertEquals(listOf(""), lines.drop(3))
    }
}
