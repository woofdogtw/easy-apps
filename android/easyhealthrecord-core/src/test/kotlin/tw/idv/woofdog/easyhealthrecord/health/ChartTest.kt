package tw.idv.woofdog.easyhealthrecord.health

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ChartTest {
    private val day = 1440L

    @Test
    fun theMarksAreRoundNumbers() {
        assertEquals(
            listOf(0.05, 0.2, 5.0, 10.0, 20.0),
            listOf(0.03, 0.2, 3.0, 7.0, 11.0).map { step(it) }.map { Math.round(it * 100) / 100.0 },
        )
        val scale = Scale.of(listOf(Place(0, 70.0), Place(10, 80.0)))!!
        assertEquals(listOf(70.0, 75.0, 80.0), scale.marks)
        assertNull(Scale.of(emptyList()))
        // One value alone is in the middle.
        val one = Scale.of(listOf(Place(5, 70.0)))!!
        assertEquals(0.5f, one.across(5))
        assertEquals(0.5f, one.down(70.0))
        assertEquals(1, one.dates().size)
    }

    @Test
    fun pointsArePlacedByTheirTime() {
        val places = listOf(Place(0, 1.0), Place(10 * day, 2.0), Place(40 * day, 3.0))
        val scale = Scale.of(places)!!
        assertEquals(0.25f, scale.across(10 * day))
        assertEquals(
            listOf(0, 1, 1, 2, 2),
            listOf(0f, 0.2f, 0.6f, 0.7f, 2f).map { scale.nearest(places, it) },
        )
        assertEquals(listOf("1/1", "1/14", "1/27", "2/10"), scale.dates().map { it.second })
        val long = Scale.of(listOf(Place(0, 1.0), Place(730 * day, 2.0)))!!
        assertEquals("1972/1", long.dates()[3].second)
    }
}
