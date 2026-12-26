package tw.idv.woofdog.easyhealthrecord.health

import java.math.BigDecimal
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ContentTest {
    private fun record(id: Long, date: Int) =
        Record(
            id,
            Entry(
                Moment.of(Date(date), 8, 0),
                listOf(BigDecimal.valueOf(50 + id, 1), BigDecimal.ZERO),
            ),
        )

    /** Headers as negative months, records as their numbers. */
    private fun rows(content: Content): List<Long> =
        (0 until content.rowCount).map {
            when (val row = content.row(it)!!) {
                is Row.MonthRow -> -row.month.yearMonth.toLong()
                is Row.Item -> row.record.id
            }
        }

    private fun sample() =
        Content.of(listOf(record(1, 20260105), record(2, 20260120), record(3, 20260301)))

    @Test
    fun rowsAreGroupedByMonth() {
        var content = sample()
        assertEquals(listOf(-202601L, 1, 2, -202603, 3), rows(content))
        assertNull(content.row(5))
        assertEquals(1, content.rowOf(1))
        assertEquals(4, content.rowOf(3))
        assertNull(content.rowOf(9))
        assertEquals(3, content.rowOfMonth(1))
        assertEquals(listOf(0, 0, 1, 1), listOf(0, 2, 3, 4).map { content.monthOf(it) })

        content = content.withRange(Date(20260110)..Date(20260301))
        assertEquals(listOf(-202601L, 2, -202603, 3), rows(content))
        assertEquals(3, content.rowOf(3))
        assertEquals(3, content.all.size)

        content = content.withRange(Date(20270101)..Date(20270101))
        assertTrue(rows(content).isEmpty())
        assertNull(Content.of(emptyList()).row(0))
    }

    @Test
    fun changesKeepTheOrder() {
        var content = sample()
        content = content.insert(record(4, 20260105))
        assertEquals(listOf(-202601L, 1, 4, 2, -202603, 3), rows(content))
        content = content.replace(record(1, 20260401))
        assertEquals(listOf(-202601L, 4, 2, -202603, 3, -202604, 1), rows(content))
        content = content.remove(3)
        assertEquals(listOf(-202601L, 4, 2, -202604, 1), rows(content))
    }

    @Test
    fun aColumnHasTheSameNumberOfDecimals() {
        val content = sample()
        assertEquals("5.0", content.text(0, BigDecimal(5)))
        assertEquals("", content.text(0, BigDecimal.ZERO))
        assertEquals("5", content.text(1, BigDecimal(5)))
    }
}
