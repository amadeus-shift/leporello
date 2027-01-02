package ch.familyalbum

import java.time.LocalDate
import java.time.YearMonth

/** What the list shows, line by line. */
sealed interface Row {
    val key: String

    data class Month(val month: YearMonth) : Row {
        override val key = "m$month"
    }

    data class Photos(val photos: List<Photo>, val trip: Boolean) : Row {
        override val key = "p${photos.first().id}"
    }

    /** Closed trip and head of the open one share the key, so the trip stays where it was tapped. */
    data class Trip(val trip: Block.Trip, val open: Boolean) : Row {
        override val key = "t${trip.album}"
    }

    data class Day(val album: Long, val day: LocalDate) : Row {
        override val key = "d$album-$day"
    }

    data class End(val trip: Block.Trip) : Row {
        override val key = "e${trip.album}"
    }
}

/** Longer than this, and an album is no longer one trip or one feast but a theme, like a garden through the years. */
private const val TOGETHER = 92L

/** The pictures of such an album stay on their days, among those without an album. All others remain one block. */
fun spread(blocks: List<Block>): List<Block> {
    fun wide(block: Block) = block is Block.Trip && block.first.plusDays(TOGETHER) < block.last
    if (blocks.none(::wide)) return blocks
    val (loose, trips) = blocks.partition { it is Block.Single || wide(it) }
    val days = loose.photos().groupBy { it.day }.values.map { day -> Block.Single(day.sortedWith(compareBy({ it.taken }, { it.id }))) }
    // As in the core: a trip stands where it ended, below the single pictures of that day.
    return (days + trips).sortedByDescending { if (it is Block.Trip) it.last else (it as Block.Single).photos.first().day }
}

fun rows(blocks: List<Block>, columns: Int, open: Set<Long>): List<Row> = buildList {
    var month: YearMonth? = null
    val waiting = mutableListOf<Photo>()
    fun flush() {
        waiting.chunked(columns).forEach { add(Row.Photos(it, trip = false)) }
        waiting.clear()
    }
    fun month(day: LocalDate) {
        val next = YearMonth.from(day)
        if (next == month) return
        flush()
        month = next
        add(Row.Month(next))
    }
    for (block in blocks) when (block) {
        is Block.Single -> block.photos.forEach {
            month(it.day)
            waiting += it
        }
        is Block.Trip -> {
            month(block.last)
            flush()
            val isOpen = block.album in open
            add(Row.Trip(block, isOpen))
            if (isOpen) {
                albumRows(block.album, block.photos, columns).forEach { add(if (it is Row.Photos) it.copy(trip = true) else it) }
                add(Row.End(block))
            }
        }
    }
    flush()
}

/** The pages of one album, day by day. */
fun albumRows(album: Long, photos: List<Photo>, columns: Int): List<Row> = photos.groupBy { it.day }.flatMap { (day, ofDay) ->
    listOf(Row.Day(album, day)) + ofDay.chunked(columns).map { Row.Photos(it, trip = false) }
}
