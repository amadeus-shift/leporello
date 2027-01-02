package ch.familyalbum

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class FamilyTest {
    private val mama = Person(1, "Mama", null, Role.Founder)
    private val papa = Person(2, "Papa", "Mama", Role.Admin)
    private val lina = Person(3, "Lina", "Mama")
    private val noah = Request(4, "Noah", "Lina")
    private fun seenBy(person: Person) = Family("Muster", person.id, listOf(mama, papa, lina), listOf(noah))

    @Test fun `every admin confirms, members do not`() {
        for (admin in listOf(mama, papa)) {
            val after = seenBy(admin).confirm(noah)
            assertEquals("Lina", after.members.last().invitedBy)
            assertEquals(Role.Member, after.members.last().role)
            assertTrue(after.requests.isEmpty())
        }
        assertEquals(seenBy(lina), seenBy(lina).confirm(noah))
        assertEquals(seenBy(lina), seenBy(lina).decline(noah))
    }

    @Test fun `a declined person is not let in afterwards`() {
        val declined = seenBy(mama).decline(noah)
        assertEquals(declined, declined.confirm(noah))
        assertEquals(3, declined.members.size)
    }

    @Test fun `everyone removes members, nobody removes admins or themselves`() {
        assertEquals(listOf(mama, papa), seenBy(papa).remove(lina).members)
        assertFalse(seenBy(mama).canRemove(papa))
        assertFalse(seenBy(lina).canRemove(mama))
        assertFalse(seenBy(lina).canRemove(lina))
    }

    @Test fun `only the founder appoints admins`() {
        assertEquals(Role.Admin, seenBy(mama).setAdmin(lina, true).members[2].role)
        assertEquals(Role.Member, seenBy(mama).setAdmin(papa, false).members[1].role)
        assertEquals(seenBy(papa), seenBy(papa).setAdmin(lina, true))
        assertFalse(seenBy(mama).canSetAdmin(mama))
    }

    @Test fun `an empty album alone does not promise pictures`() {
        val now = Instant.parse("2027-01-02T12:00:00Z")
        fun devices(hours: Long) = listOf(Device(1, true, now.minusSeconds(hours * 3600)), Device(2, false, now.minusSeconds(900_000)))
        val alone = Family("Muster", 1, listOf(mama), devices = devices(1).take(1))
        assertFalse(alone.expects(now))
        assertTrue(alone.copy(devices = devices(1)).expects(now))
        assertFalse(alone.copy(devices = devices(48)).expects(now))
        assertTrue(alone.copy(members = listOf(mama.copy(missing = 3))).expects(now))
        assertTrue(alone.copy(members = listOf(mama, papa.copy(online = true, busy = true))).expects(now))
        assertFalse(alone.copy(members = listOf(mama, papa.copy(online = true)), devices = devices(48)).expects(now))
    }
}
