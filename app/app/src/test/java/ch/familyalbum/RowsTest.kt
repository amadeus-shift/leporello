package ch.familyalbum

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class RowsTest {
    private fun photos(first: Long, count: Int, day: String) = List(count) { Photo(first + it, LocalDate.parse(day).atStartOfDay()) }

    private val trip = Block.Trip(7, "Tessin", 20, photos(20, 4, "2026-08-04") + photos(30, 1, "2026-08-11"))
    private val blocks = listOf(
        Block.Single(photos(1, 2, "2026-08-20")),
        Block.Single(photos(5, 2, "2026-08-19")),
        trip,
        Block.Single(photos(50, 1, "2026-07-30")),
    )

    @Test
    fun daysOfAMonthFlowTogetherAndTripStaysClosed() =
        assertEquals(listOf("m2026-08", "p1", "p6", "t7", "m2026-07", "p50"), rows(blocks, 3, emptySet()).map { it.key })

    @Test
    fun openTripShowsItsDaysAndItsEnd() = assertEquals(
        listOf("m2026-08", "p1", "p6", "t7", "d7-2026-08-04", "p20", "p23", "d7-2026-08-11", "p30", "e7", "m2026-07", "p50"),
        rows(blocks, 3, setOf(7)).map { it.key },
    )

    @Test
    fun aThemeStaysOnItsDaysAndATripTogether() {
        val garden = Block.Trip(8, "Garten", 60, photos(60, 1, "2024-05-01") + photos(61, 1, "2026-08-04") + photos(0, 1, "2026-08-20"))
        val spread = spread(blocks.take(2) + garden + trip + blocks.last())
        assertEquals(listOf("m2026-08", "p0", "p5", "t7", "p61", "m2026-07", "p50", "m2024-05", "p60"), rows(spread, 3, emptySet()).map { it.key })
        assertEquals((blocks + garden).photos().map { it.id }.toSet(), spread.photos().map { it.id }.toSet())
        assertEquals(blocks, spread(blocks))
    }

    @Test
    fun noPhotoIsLostAndKeysAreUniqueAtEveryDensity() {
        val all = blocks.flatMap { if (it is Block.Single) it.photos else trip.photos }
        for (columns in 2..6) {
            val rows = rows(blocks, columns, setOf(7))
            assertEquals(all, rows.filterIsInstance<Row.Photos>().flatMap { it.photos })
            assertEquals(rows.size, rows.map { it.key }.toSet().size)
        }
        assertEquals(emptyList<Row>(), rows(emptyList(), 3, emptySet()))
    }
}
