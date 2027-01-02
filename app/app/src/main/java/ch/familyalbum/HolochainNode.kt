package ch.familyalbum

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.util.Log
import ch.familyalbum.core.Album as Core
import ch.familyalbum.core.Listener
import ch.familyalbum.core.NewsView
import ch.familyalbum.core.PictureView
import ch.familyalbum.core.ReactionView
import ch.familyalbum.core.RoleView
import ch.familyalbum.core.View
import ch.familyalbum.core.Where
import ch.familyalbum.core.Whereabouts
import ch.familyalbum.core.readTicket
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneOffset
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.buffer
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.asFlow
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

class Servers(val bootstrap: String, val relay: String)

/** For development. Before the first release Volla has to agree, or the family gets a server of its own. */
val volla = Servers("https://relay2.volla.tech", "https://iroh-relay.volla.tech")

/** The family on this phone, kept in step with the others by Holochain. */
class HolochainNode(private val context: Context, private val servers: Servers) : Node {
    override val setup = MutableStateFlow<Setup>(Setup.Preparing(0, 0))
    override val timeline = MutableStateFlow<List<Block>>(emptyList())
    override val albums = MutableStateFlow<List<Album>>(emptyList())
    override val bin = MutableStateFlow<List<Binned>>(emptyList())
    override val family = MutableStateFlow(Family("", 0, emptyList()))
    override val families = MutableStateFlow<List<Circle>>(emptyList())
    override val news = MutableStateFlow<List<News>>(emptyList())
    override val adding = MutableStateFlow<Adding?>(null)

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val core = CompletableDeferred<Core>()
    private val changes = Channel<Unit>(Channel.CONFLATED)
    private val listener = object : Listener {
        override fun changed() {
            changes.trySend(Unit)
        }
    }

    init {
        scope.launch {
            HolochainPart.load(context) { setup.value = it }
            Native.init(context)
            val dir = File(context.noBackupFilesDir, "album")
            core.complete(Core.open(dir.path, DiskKey.get(context), servers.bootstrap, servers.relay, listener))
            changes.trySend(Unit)
            for (change in changes) show(core.await().view())
        }
    }

    /** While somebody looks at the app it asks for news more often. */
    override fun open(open: Boolean) = act {
        looking = open
        pace(it)
        if (open) it.opened()
    }

    override fun hurry(hurry: Boolean) = act {
        hurrying = hurry
        pace(it)
    }

    @Volatile private var looking = false
    @Volatile private var hurrying = false

    private fun pace(core: Core) = core.pace(if (looking) 1_000uL else if (hurrying) 2_000uL else 60_000uL)

    override fun online() = act { it.online() }

    override fun hold(hold: Boolean) = act { it.hold(hold) }

    /** Something may just not be possible, as long as a key is on its way for example. That must never end the app. */
    private suspend fun <T> ask(otherwise: T, what: suspend () -> T): T = withContext(Dispatchers.IO) {
        try {
            what()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "did not work", e)
            otherwise
        }
    }

    private fun act(what: (Core) -> Unit) {
        scope.launch {
            try {
                what(core.await())
            } catch (e: Exception) {
                Log.w(TAG, "did not work", e)
            }
        }
    }

    private fun show(view: View) {
        val photos = view.blocks.flatMap { it.pictures }.associate { it.id to it.photo() }
        val byAlbum = view.blocks.filter { it.album != null }.associate { it.album!! to it.pictures.map { p -> photos.getValue(p.id) } }
        val inAlbum = byAlbum.values.flatMapTo(HashSet()) { list -> list.map { it.id } }
        val loose = photos.values.filter { it.id !in inAlbum }.groupBy { it.day.year }
        albums.value = view.albums.map { a ->
            val texts = a.texts.filter { it.text.isNotEmpty() || it.before != null }.associate { it.day to Text(it.text, it.by, it.before) }
            Album(
                a.id, a.title, byAlbum[a.id] ?: a.year?.let(loose::get).orEmpty(),
                a.cover, texts[null], texts.entries.mapNotNull { (day, text) -> day?.let { LocalDate.ofEpochDay(it.toLong()) to text } }.toMap(),
                a.place is Whereabouts.Leaving,
                (a.place as? Whereabouts.Away)?.let { Away(LocalDate.ofEpochDay(it.first.toLong()), LocalDate.ofEpochDay(it.last.toLong()), it.pictures.toInt(), it.bytes.toLong(), bitmap(it.cover)) },
                a.deleted?.let(Instant::ofEpochMilli), a.year, a.mayDelete, a.own.toInt(),
            )
        }
        val byId = albums.value.associateBy { it.id }
        timeline.value = view.blocks.map { block ->
            val pictures = block.pictures.map { photos.getValue(it.id) }
            val album = block.album?.let(byId::get)
            if (album == null) Block.Single(pictures) else Block.Trip(album.id, album.title, album.cover ?: pictures[pictures.size / 3].id, pictures)
        }
        bin.value = view.bin.map { Binned(it.pictures.map { p -> p.photo() }, Instant.ofEpochMilli(it.deleted)) }
        family.value = Family(
            view.family, view.me,
            view.people.map {
                Person(
                    it.id, it.name, it.invitedBy,
                    when (it.role) {
                        RoleView.HEAD -> Role.Founder
                        RoleView.ADMIN -> Role.Admin
                        RoleView.MEMBER -> Role.Member
                    },
                    it.missing.toInt(), it.daysAway.toInt(), it.online, it.busy, face = it.face,
                )
            },
            view.asking.map { Request(it.id, it.name, it.invitedBy, it.own) },
            view.devices.map { Device(it.id, it.`this`, Instant.ofEpochMilli(it.since)) },
            view.takeover?.let { Takeover(it.by, it.daysLeft.toInt()) }, view.mayTakeOver, view.id,
        )
        families.value = view.families.map { f ->
            Circle(f.id, f.name, f.people.toInt(), f.waiting, f.spent, f.removed, f.leaving, f.ends?.toInt(), f.onlyHere.toInt(), f.shade.toInt(), f.fresh, f.news, f.asking.map { Request(it.id, it.name, it.invitedBy, it.own) }, f.takeover, f.said.map { NewComment(it.id, it.picture, it.by, it.text, it.arrived) })
        }
        news.value = view.news.map {
            when (it) {
                is NewsView.Joined -> News.Joined(it.name, it.invitedBy)
                is NewsView.NewDevice -> News.NewDevice(it.name)
                is NewsView.Removed -> News.Removed(it.name, it.by)
            }
        }
        // Last, so that nobody sees an empty family for a moment.
        setup.value = when (val place = view.place) {
            is Where.Outside -> Setup.Ready
            is Where.Waiting -> Setup.Waiting(place.family, place.name, place.spent, place.own)
            is Where.Inside -> Setup.Inside
            is Where.Removed -> Setup.Removed(view.family)
        }
    }

    private fun PictureView.photo() = Photo(
        id, LocalDateTime.ofEpochSecond(taken, 0, ZoneOffset.UTC), by, width.toInt(), height.toInt(), bytes.toLong(),
        videoSeconds?.toInt(), mime, mayDelete, comments.toInt(), new, said?.let { Said(it.by, it.text) },
    )

    override fun useVolla(yes: Boolean) = Unit

    override fun read(code: String) = readTicket(code)?.let { Ticket(code, it.family, it.invitedBy, it.pictures.toInt(), it.bytes.toLong(), it.own) }

    override fun found(name: String, family: String, face: ByteArray?) = act { it.found(name, family, face) }

    override fun join(ticket: Ticket, name: String, face: ByteArray?) = act { it.join(ticket.code, name, face) }

    override fun switchTo(family: Long) = act { it.switchTo(family) }

    override fun forget(family: Long) = act { it.forget(family) }

    override fun leave(family: Long, heir: Long?) = act { it.leave(family, heir) }

    override fun dissolve(family: Long) = act { it.dissolve(family) }

    override fun stay(family: Long) = act { it.stay(family) }

    override fun renameFamily(name: String) = act { it.renameFamily(name) }

    override suspend fun invite(own: Boolean): String? = ask(null) { core.await().invite(own) }

    override fun confirm(request: Request) = act { it.confirm(request.id) }

    override fun decline(request: Request) = act { it.decline(request.id) }

    override fun remove(person: Person) = act { it.remove(person.id) }

    override fun setAdmin(person: Person, admin: Boolean) = act { it.setAdmin(person.id, admin) }

    override fun handOver(person: Person) = act { it.handOver(person.id) }

    override fun takeOver() = act { it.takeOver() }

    override fun stopTakeover() = act { it.stopTakeover() }

    override fun rename(name: String) = act { it.rename(name) }

    override fun setFace(picture: ByteArray?) = act { it.setFace(picture ?: ByteArray(0)) }

    override suspend fun face(person: Long): Bitmap? = ask(null) { core.await().face(person)?.let(::readFace) }

    override fun remove(device: Device) = act { it.removeDevice(device.id) }

    private val one = Mutex()

    override fun add(files: List<Uri>, album: Long?) {
        // The person may look at another family before all are in.
        val to = family.value.id
        adding.update { Adding(it?.done ?: 0, (it?.total ?: 0) + files.size, it?.failed ?: 0) }
        scope.launch {
            one.withLock {
                // The next picture is being prepared while the last one is going in.
                files.asFlow().map { it to runCatching { context.describe(it) } }.buffer(1).flowOn(Dispatchers.IO).collect { (file, new) ->
                    val worked = runCatching {
                        val described = new.getOrThrow()
                        val descriptor = context.contentResolver.openFileDescriptor(file, "r")!!.detachFd()
                        core.await().add(to, album, descriptor, described)
                    }.onFailure { Log.w(TAG, "could not add a file", it) }.isSuccess
                    adding.update { it?.copy(done = it.done + 1, failed = it.failed + if (worked) 0 else 1) }
                }
            }
            // A failure stays visible until the next time.
            delay(if (adding.value?.failed == 0) 800 else 6_000)
            adding.update { it?.takeIf { it.done < it.total } }
        }
    }

    override suspend fun newAlbum(title: String): Long? = ask(null) { core.await().newAlbum(title) }

    override fun rename(album: Long, title: String) = act { it.renameAlbum(album, title) }

    override fun delete(album: Long, own: Boolean) = act { it.deleteAlbum(album, own) }

    override fun restore(album: Long) = act { it.restoreAlbum(album) }

    override fun restore(photos: List<Long>) = act { core -> photos.forEach(core::restore) }

    override fun drop(album: Long) = act { it.dropAlbum(album) }

    override fun fetch(album: Long) = act { it.fetchAlbum(album) }

    override fun write(album: Long, day: LocalDate?, text: String) = act { it.write(album, day?.toEpochDay()?.toInt(), text) }

    override fun textSeen(album: Long, day: LocalDate?) = act { it.textSeen(album, day?.toEpochDay()?.toInt()) }

    override fun setCover(photo: Long) = act { it.setCover(photo) }

    override fun move(photos: List<Long>, album: Long?) = act { core -> photos.forEach { core.moveTo(it, album) } }

    override fun delete(photos: List<Long>) = act { core -> photos.forEach(core::delete) }

    override suspend fun comments(photo: Long): List<Comment> = ask(emptyList()) {
        core.await().comments(photo).map { Comment(it.id, it.byId, it.by, Instant.ofEpochMilli(it.time), it.text, it.mayDelete, it.mayEdit, it.edited, it.answers, it.reactions.map(::reaction)) }
    }

    private fun reaction(r: ReactionView) = Reaction(r.emoji, r.by, r.mine)

    override suspend fun comment(photo: Long, text: String, answers: Long?) = withContext(Dispatchers.IO) { core.await().comment(photo, text, answers) }

    override suspend fun editComment(photo: Long, comment: Long, text: String) = withContext(Dispatchers.IO) { core.await().editComment(photo, comment, text) }

    override suspend fun reactions(photo: Long) = ask(emptyList()) { core.await().reactions(photo).map(::reaction) }

    override suspend fun react(photo: Long, comment: Long?, emoji: String?) = withContext(Dispatchers.IO) { core.await().react(photo, comment, emoji.orEmpty()) }

    override suspend fun whoHas(photo: Long) = ask(emptySet()) { core.await().whoHas(photo).toSet() }

    override suspend fun deleteComment(photo: Long, comment: Long) = withContext(Dispatchers.IO) { core.await().deleteComment(photo, comment) }

    override fun seen() = act { it.seen() }

    override suspend fun preview(photo: Long): Bitmap? = withContext(Dispatchers.IO) {
        try {
            core.await().preview(photo)?.let(::bitmap)
        } catch (e: Exception) {
            Log.w(TAG, "no preview", e)
            null
        }
    }

    override fun original(photo: Photo): Flow<Original> = flow {
        val core = core.await()
        while (true) {
            val at = core.progress(photo.id)
            if (at.here == at.all) break
            emit(Original.Loading(at.here.toFloat() / at.all.toFloat()))
            delay(400)
        }
        if (photo.videoSeconds != null) return@flow emit(Original.Playable)
        val picture = decode(core.read(photo.id, 0uL, photo.bytes.toUInt()))
        emit(picture?.let(Original::Ready) ?: Original.Unreadable)
    }.flowOn(Dispatchers.IO)

    override fun read(photo: Long, offset: Long, length: Int): ByteArray = kotlinx.coroutines.runBlocking { core.await() }.read(photo, offset.toULong(), length.toUInt())

    private fun bitmap(bytes: ByteArray): Bitmap? = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
}

private const val TAG = "FamilyAlbum"

object Native {
    /** Has to run once before anything else of [HolochainPart]. */
    external fun init(context: Context)
}
