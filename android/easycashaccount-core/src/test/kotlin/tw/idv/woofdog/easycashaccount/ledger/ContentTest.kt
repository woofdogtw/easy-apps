package tw.idv.woofdog.easycashaccount.ledger

import java.math.BigDecimal
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ContentTest {
    private fun transaction(no: Long, date: Int) =
        Transaction(no, Entry(Date(date), "Food", Kind.EXPENSE, BigDecimal.ONE, "", ""))

    /** Headers as negative months, transactions as their numbers. */
    private fun rows(content: Content): List<Long> =
        (0 until content.rowCount).map {
            when (val row = content.row(it)!!) {
                is Row.MonthRow -> -row.month.yearMonth.toLong()
                is Row.Item -> row.transaction.no
            }
        }

    private fun sample() =
        Content.of(
            listOf(transaction(1, 20260105), transaction(2, 20260120), transaction(3, 20260301)),
        )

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

        content = content.withRange(Date(20260110)..Date(20260331))
        assertEquals(listOf(-202601L, 2, -202603, 3), rows(content))
        assertEquals(3, content.rowOf(3))
        assertEquals(3, content.all.size)

        content = content.withRange(Date(20270101)..Date(20270101))
        assertEquals(emptyList<Long>(), rows(content))
        assertNull(Content.of(emptyList()).row(0))
    }

    @Test
    fun changesKeepTheOrder() {
        var content = sample().insert(transaction(4, 20260105))
        assertEquals(listOf(-202601L, 1, 4, 2, -202603, 3), rows(content))
        content = content.replace(transaction(1, 20260401))
        assertEquals(listOf(-202601L, 4, 2, -202603, 3, -202604, 1), rows(content))
        content = content.remove(3)
        assertEquals(listOf(-202601L, 4, 2, -202604, 1), rows(content))
        assertEquals(0, BigDecimal(3).compareTo(content.sums.expense))
    }

    @Test
    fun neighbors() {
        val content = sample()
        assertEquals(3L, content.neighbor(2, true))
        assertEquals(1L, content.neighbor(2, false))
        assertNull(content.neighbor(3, true))
        assertNull(content.neighbor(9, true))
    }
}
