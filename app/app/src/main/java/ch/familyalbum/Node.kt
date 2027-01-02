package ch.familyalbum

import android.graphics.Bitmap
import android.net.Uri
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/** What was deleted together comes back together. */
data class Binned(val photos: List<Photo>, val deleted: Instant)

data class Photo(
    val id: Long,
    val taken: LocalDateTime,
    val by: String = "",
    val width: Int = 4080,
    val height: Int = 3072,
    val bytes: Long = 0,
    val videoSeconds: Int? = null,
    val type: String = "image/jpeg",
    /** Only whoever put it in, and admins. */
    val mayDelete: Boolean = false,
    val comments: Int = 0,
    /** Arrived since the person last looked at what is new. */
    val isNew: Boolean = false,
    /** What somebody else said about it since then. */
    val said: Said? = null,
) {
    val day: LocalDate = taken.toLocalDate()
}

data class Said(val by: String, val text: String)

sealed interface Original {
    data class Loading(val progress: Float) : Original
    data class Ready(val bitmap: Bitmap) : Original

    /** A video, complete and ready to be played. */
    data object Playable : Original

    /** All there, but this phone cannot show it. */
    data object Unreadable : Original
}

/** One entry of the timeline, newest first. The Rust core does the ordering (core/src/timeline.rs). */
sealed interface Block {
    data class Single(val photos: List<Photo>) : Block

    data class Trip(val album: Long, val title: String, val cover: Long, val photos: List<Photo>) : Block {
        val first = photos.first().day
        val last = photos.last().day
    }
}

data class Text(val text: String, val by: String, val before: String? = null)

data class Album(
    val id: Long,
    val title: String,
    val photos: List<Photo>,
    val cover: Long? = null,
    val text: Text? = null,
    val days: Map<LocalDate, Text> = emptyMap(),
    val leaving: Boolean = false,
    /** Set if the album is not on this phone. */
    val away: Away? = null,
    /** In the bin since then. */
    val deleted: Instant? = null,
    /** Pictures of a year that belong to no album. */
    val year: Int? = null,
    /** This person made it, or is an admin. */
    val mayDelete: Boolean = false,
    /** So many pictures in it are theirs. */
    val own: Int = 0,
) {
    val bytes = away?.bytes ?: photos.sumOf { it.bytes }
    val count = away?.count ?: photos.size
}

class Away(val first: LocalDate, val last: LocalDate, val count: Int, val bytes: Long, val cover: Bitmap?)

data class Comment(
    val id: Long, val byId: Long, val by: String, val time: Instant, val text: String, val mayDelete: Boolean,
    val mayEdit: Boolean = false, val edited: Boolean = false, val answers: Long? = null, val reactions: List<Reaction> = emptyList(),
)

data class Reaction(val emoji: String, val by: List<String>, val mine: Boolean)

sealed interface News {
    data class Joined(val name: String, val invitedBy: String?) : News
    data class NewDevice(val name: String) : News
    data class Removed(val name: String, val by: String) : News
}

/** Pictures on their way from this phone into the album. */
data class Adding(val done: Int, val total: Int, val failed: Int = 0)

/** How far this phone is on its way into a family. */
sealed interface Setup {
    /** A matching Volla Cloud is on this phone; the one question before the start. */
    data object AskVolla : Setup

    data class Preparing(val done: Int, val total: Int) : Setup

    data object NoInternet : Setup

    data object Ready : Setup

    /** Scanned and asked; an admin still has to confirm. */
    data class Waiting(val family: String, val name: String, val spent: Boolean = false, val own: Boolean = false) : Setup

    data object Inside : Setup

    /** Somebody removed this person. What is here stays, nothing new arrives. */
    data class Removed(val family: String) : Setup
}

/** What an invitation says before one joins. [own] is for a further device of the same person. */
data class Ticket(val code: String, val family: String, val invitedBy: String, val pictures: Int, val bytes: Long, val own: Boolean = false)

/** The only door to Holochain. [SampleNode] shows the app without it. */
interface Node {
    val setup: StateFlow<Setup>
    val timeline: StateFlow<List<Block>>
    val albums: StateFlow<List<Album>>

    /** Deleted pictures this person may bring back, the latest first. */
    val bin: StateFlow<List<Binned>>
    /** The family being shown. */
    val family: StateFlow<Family>

    /** All families on this phone. Nothing of one shows in another. */
    val families: StateFlow<List<Circle>>
    val news: StateFlow<List<News>>
    val adding: StateFlow<Adding?>

    /** Somebody looks at the app, or stops doing so. */
    fun open(open: Boolean)

    /** While pictures are exchanged it looks more often, even if nobody has the app open. */
    fun hurry(hurry: Boolean)

    /** The phone has a network, or another one than before. Android tells only apps, not the part that syncs. */
    fun online()

    /** Holds back all albums. What is here can still be seen, and the family itself stays in step. */
    fun hold(hold: Boolean)

    fun useVolla(yes: Boolean)

    /** The Volla Cloud does the work in the background, and has its own rules for that. */
    val throughVolla: Boolean get() = false

    /** Null if the code is not an invitation of this app. */
    fun read(code: String): Ticket?

    /** Further ones may follow the first. */
    fun found(name: String, family: String, face: ByteArray? = null)

    /** Another family stays in view until an admin has confirmed. */
    fun join(ticket: Ticket, name: String, face: ByteArray? = null)

    fun switchTo(family: Long)

    /** Forgets a family on this phone, with all pictures. The others keep everything. */
    fun forget(family: Long)

    /** Out of sight at once, and gone once the others have everything. The head names an [heir] from among the members. */
    fun leave(family: Long, heir: Long? = null)

    /** Only for the head: ends the family for everybody in thirty days. */
    fun dissolve(family: Long)

    /** Takes back leaving or ending. */
    fun stay(family: Long)

    fun renameFamily(name: String)

    /** Text for the QR code: a ticket for one person or one device, without the family key. */
    suspend fun invite(own: Boolean = false): String?

    fun confirm(request: Request)

    fun decline(request: Request)

    fun remove(person: Person)

    fun setAdmin(person: Person, admin: Boolean)

    fun handOver(person: Person)

    fun takeOver()

    fun stopTakeover()

    fun rename(name: String)

    /** One's own picture, null to take it away. */
    fun setFace(picture: ByteArray?)

    suspend fun face(person: Long): Bitmap?

    fun remove(device: Device)

    /** Copies the files in, unchanged, into [album] or to the pictures without one. */
    fun add(files: List<Uri>, album: Long?)

    suspend fun newAlbum(title: String): Long?

    fun rename(album: Long, title: String)


    /** Its pictures stay in the timeline. With [own] this person takes theirs away as well, never those of others. */
    fun delete(album: Long, own: Boolean)

    fun restore(album: Long)
    fun restore(photos: List<Long>)

    fun drop(album: Long)

    fun fetch(album: Long)

    /** For one day, or for the whole album. */
    fun write(album: Long, day: LocalDate?, text: String)

    fun textSeen(album: Long, day: LocalDate?)

    fun setCover(photo: Long)

    fun move(photos: List<Long>, album: Long?)

    fun delete(photos: List<Long>)

    suspend fun comments(photo: Long): List<Comment>

    suspend fun comment(photo: Long, text: String, answers: Long? = null)

    suspend fun editComment(photo: Long, comment: Long, text: String)

    /** To the picture itself. */
    suspend fun reactions(photo: Long): List<Reaction>

    /** To the picture, or to one of its [comment]s. Null takes it away. */
    suspend fun react(photo: Long, comment: Long?, emoji: String?)

    /** The people who have the original. */
    suspend fun whoHas(photo: Long): Set<Long>

    suspend fun deleteComment(photo: Long, comment: Long)

    fun seen()

    /** Small stored picture for grids; null if it has not arrived yet. */
    suspend fun preview(photo: Long): Bitmap?

    /** The untouched original, piece by piece. */
    fun original(photo: Photo): Flow<Original>

    /** A part of the original, decrypted in memory. Blocks. */
    fun read(photo: Long, offset: Long, length: Int): ByteArray
}
