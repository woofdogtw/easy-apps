package tw.idv.woofdog.easyhealthrecord.health

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ColumnsTest {
    @Test
    fun everyKindDecidesByItself() {
        val fits = { room: Float -> Kind.entries.map { Columns.table(it, room) != null } }
        assertEquals(listOf(true, true, true), fits(750f))
        assertEquals(listOf(false, true, true), fits(720f))
        assertEquals(listOf(false, false, true), fits(450f))
        assertEquals(listOf(false, false, false), fits(420f))
    }

    @Test
    fun theColumnsFillTheRoom() {
        for (kind in Kind.entries) {
            for (room in listOf(760f, 900f, 1500f)) {
                val c = Columns.table(kind, room)!!
                assertEquals(kind.fields.size, c.values.size)
                assertTrue(c.values.all { it <= 80f })
                val sum = c.time + c.values.sum() + (c.meal ?: 0f)
                assertEquals(room, sum + c.comment + 16f, 0.001f)
            }
        }
        assertTrue(Columns.table(Kind.WEIGHT, 760f)!!.twoLines)
        assertFalse(Columns.table(Kind.WEIGHT, 1500f)!!.twoLines)
        assertFalse(Columns.table(Kind.GLUCOSE, 440f)!!.twoLines)
    }

    @Test
    fun theCellsFitIntoNarrowWindows() {
        assertEquals(66f, Columns.cell(Kind.WEIGHT, 330f))
        assertEquals(110f, Columns.cell(Kind.GLUCOSE, 700f))
    }
}
