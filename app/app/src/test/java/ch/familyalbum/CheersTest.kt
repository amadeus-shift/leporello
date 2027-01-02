package ch.familyalbum

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Test

class CheersTest {
    @Test
    fun onlyWhatOthersChose() {
        val comment = Comment(5, 1, "Papa", Instant.EPOCH, "Schön", false, reactions = listOf(Reaction("👍", listOf("Mama"), true), Reaction("🎉", listOf("Lina"), false)))
        val all = cheers(listOf(Reaction("❤️", listOf("Mama", "Papa"), true)), listOf(comment), "Mama")
        assertEquals(listOf(Cheer(null, "❤️", "Papa"), Cheer(5, "🎉", "Lina")), all)
    }
}
