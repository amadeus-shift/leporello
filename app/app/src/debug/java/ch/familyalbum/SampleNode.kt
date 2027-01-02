package ch.familyalbum

import android.graphics.Bitmap
import android.net.Uri
import java.time.Instant
import java.time.LocalDate
import java.util.Locale
import kotlin.random.Random
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The pictures for the README and the stores are taken of it, in two languages. */
private fun say(german: String, english: String) = if (Locale.getDefault().language == "de") german else english

private val MAMA = say("Mama", "Mum")
private val PAPA = say("Papa", "Dad")
private val FAMILY = say("Muster", "Miller")

/** Invented family with drawn pictures, so the interface can be built before Holochain is connected. */
class SampleNode : Node {
    override val setup = MutableStateFlow<Setup>(Setup.Preparing(0, 31))

    init {
        CoroutineScope(Dispatchers.Default).launch {
            for (mb in 1..31) {
                delay(60)
                setup.value = Setup.Preparing(mb, 31)
            }
            setup.value = Setup.Ready
        }
    }

    override fun useVolla(yes: Boolean) = Unit

    override fun read(code: String) = if (code.startsWith("LEPORELLO:")) Ticket(code, FAMILY, MAMA, 2140, 8_400_000_000) else null

    override fun found(name: String, family: String, face: ByteArray?) {
        setup.value = Setup.Inside
    }

    override fun join(ticket: Ticket, name: String, face: ByteArray?) {
        setup.value = Setup.Waiting(ticket.family, name)
        scope.launch {
            delay(6_000)
            if (setup.value is Setup.Waiting) setup.value = Setup.Inside
        }
    }

    override fun switchTo(family: Long) = Unit

    override fun forget(family: Long) {
        setup.value = Setup.Ready
    }

    override fun leave(family: Long, heir: Long?) = forget(family)

    override fun dissolve(family: Long) = forget(family)

    override fun stay(family: Long) = Unit

    override fun renameFamily(name: String) = family.update { it.copy(name = name) }

    override fun online() = Unit

    override fun hold(hold: Boolean) = Unit

    override fun open(open: Boolean) = Unit

    override val timeline = MutableStateFlow(sampleTimeline())
    override val albums = MutableStateFlow(
        timeline.value.filterIsInstance<Block.Trip>().map { Album(it.album, it.title, it.photos, it.cover) }.let { all ->
            val tessin = all[0]
            all.drop(1) + listOf(
                tessin.copy(
                    text = Text(say("Unsere erste Woche am Lago Maggiore. Sieben Tage Sonne und ein Gewitter.", "Our first week at Lago Maggiore. Seven days of sun and one thunderstorm."), MAMA),
                    days = mapOf(LocalDate.of(2026, 8, 8) to Text(say("Mit dem Schiff nach Brissago. Lina ist ins Wasser gefallen und hat gelacht.", "By boat to Brissago. Lina fell into the water and laughed."), PAPA, say("Mit dem Boot nach Brissago. Lina ist ins Wasser gefallen.", "By boat to Brissago. Lina fell into the water."))),
                ),
                Album(9, "Engadin", emptyList(), away = Away(LocalDate.of(2024, 9, 1), LocalDate.of(2024, 9, 9), 326, 1_300_000_000, draw(77, 640, 480))),
                Album(10, tessin.title, tessin.photos.take(12), deleted = Instant.now().minusSeconds(5 * 86_400L)),
            )
        },
    )
    override val news = MutableStateFlow<List<News>>(listOf(News.Joined("Lina", MAMA)))
    override val adding = MutableStateFlow<Adding?>(null)
    private val talked = timeline.value.filterIsInstance<Block.Trip>().first().photos.first().id
    private val said = mutableMapOf(
        talked to listOf(
            Comment(1, 2, PAPA, Instant.now().minusSeconds(7_200), say("Da fing gleich das Gewitter an!", "The storm was about to start!"), true, reactions = listOf(Reaction("😂", listOf(MAMA, "Lina"), true))),
            Comment(2, 3, "Lina", Instant.now().minusSeconds(5_400), say("Und ich war pitschnass.", "And I was soaking wet."), true, answers = 1),
            Comment(3, 1, MAMA, Instant.now().minusSeconds(900), say("Nächstes Jahr wieder?", "Again next year?"), true, true, reactions = listOf(Reaction("❤️", listOf(PAPA, "Lina"), false))),
        ),
    )

    private fun change(album: Long, how: (Album) -> Album) = albums.update { all -> all.map { if (it.id == album) how(it) else it } }

    private fun photos(how: (Photo) -> Photo?) {
        timeline.update { blocks ->
            blocks.mapNotNull { block ->
                when (block) {
                    is Block.Single -> block.photos.mapNotNull(how).takeIf { it.isNotEmpty() }?.let(Block::Single)
                    is Block.Trip -> block.photos.mapNotNull(how).takeIf { it.isNotEmpty() }?.let { block.copy(photos = it) }
                }
            }
        }
        albums.update { all -> all.map { it.copy(photos = it.photos.mapNotNull(how)) } }
    }

    override fun handOver(person: Person) = Unit
    override fun takeOver() = family.update { it.copy(takeover = Takeover(it.self.name, 7), mayTakeOver = false) }
    override fun stopTakeover() = family.update { it.copy(takeover = null) }
    private var mine: ByteArray? = null

    override fun setFace(picture: ByteArray?) {
        mine = picture
        family.update { f -> f.copy(members = f.members.map { if (it.id == f.me) it.copy(face = picture?.let { System.nanoTime() }) else it }) }
    }

    override suspend fun face(person: Long) = mine?.let(::readFace)

    override fun rename(name: String) = family.update { f -> f.copy(members = f.members.map { if (it.id == f.me) it.copy(name = name) else it }) }
    override fun remove(device: Device) = family.update { it.copy(devices = it.devices - device) }

    override fun add(files: List<Uri>, album: Long?) {
        scope.launch {
            for (done in 0..files.size) {
                adding.value = Adding(done, files.size)
                delay(700)
            }
            adding.value = null
        }
    }

    override suspend fun newAlbum(title: String): Long {
        val id = (albums.value.maxOfOrNull { it.id } ?: 0) + 1
        albums.update { it + Album(id, title, emptyList()) }
        return id
    }

    override fun rename(album: Long, title: String) = change(album) { it.copy(title = title) }
    override fun delete(album: Long, own: Boolean) = change(album) { it.copy(deleted = Instant.now()) }
    override fun restore(album: Long) = change(album) { it.copy(deleted = null) }
    override fun drop(album: Long) = change(album) { it.copy(leaving = true) }
    override fun fetch(album: Long) = change(album) { it.copy(away = null) }
    override fun write(album: Long, day: LocalDate?, text: String) =
        change(album) { if (day == null) it.copy(text = Text(text, MAMA)) else it.copy(days = it.days + (day to Text(text, MAMA))) }
    override fun textSeen(album: Long, day: LocalDate?) = change(album) { a -> a.copy(text = a.text?.copy(before = null), days = a.days.mapValues { it.value.copy(before = null) }) }
    override fun setCover(photo: Long) = albums.update { all -> all.map { a -> if (a.photos.any { it.id == photo }) a.copy(cover = photo) else a } }
    override fun move(photos: List<Long>, album: Long?) = Unit
    override val bin = MutableStateFlow<List<Binned>>(emptyList())
    override fun delete(photos: List<Long>) {
        val gone = timeline.value.photos().filter { it.id in photos }
        photos { it.takeIf { it.id !in photos } }
        bin.update { listOf(Binned(gone, Instant.now())) + it }
    }
    override fun restore(photos: List<Long>) = bin.update { all -> all.filter { b -> b.photos.none { it.id in photos } } }
    override suspend fun comments(photo: Long) = said[photo].orEmpty()

    override fun hurry(hurry: Boolean) = Unit
    override suspend fun whoHas(photo: Long) = setOf(1L, 2L)
    override suspend fun reactions(photo: Long) = liked[photo].orEmpty()
    private val liked = mutableMapOf(talked to listOf(Reaction("❤️", listOf(PAPA, "Lina", MAMA), true)))

    private fun reacted(emoji: String?) = listOfNotNull(emoji?.let { Reaction(it, listOf(MAMA), true) })

    override suspend fun react(photo: Long, comment: Long?, emoji: String?) {
        if (comment == null) liked[photo] = reacted(emoji)
        else said[photo] = said[photo].orEmpty().map { if (it.id == comment) it.copy(reactions = reacted(emoji)) else it }
    }

    override suspend fun editComment(photo: Long, comment: Long, text: String) {
        said[photo] = said[photo].orEmpty().map { if (it.id == comment) it.copy(text = text, edited = true) else it }
    }

    override suspend fun comment(photo: Long, text: String, answers: Long?) {
        said[photo] = said[photo].orEmpty() + Comment(System.nanoTime(), 1, MAMA, Instant.now(), text, true, true, answers = answers)
        photos { if (it.id == photo) it.copy(comments = it.comments + 1) else it }
    }

    override suspend fun deleteComment(photo: Long, comment: Long) {
        said[photo] = said[photo].orEmpty().filter { it.id != comment }
        photos { if (it.id == photo) it.copy(comments = it.comments - 1) else it }
    }

    override fun seen() {
        news.value = emptyList()
        photos { it.copy(isNew = false) }
    }

    override fun read(photo: Long, offset: Long, length: Int) = ByteArray(0)

    override val families = MutableStateFlow(listOf(Circle(0, FAMILY, 5)))
    override val family = MutableStateFlow(
        Family(
            FAMILY, me = 1,
            listOf(Person(1, MAMA, null, Role.Founder), Person(2, PAPA, MAMA, missing = 12, online = true, busy = true), Person(3, "Lina", MAMA, daysAway = 5)),
            listOf(Request(4, "Noah", PAPA)), listOf(Device(1, true, Instant.now()), Device(2, false, Instant.now())),
        ),
    )

    /** As long as the real ticket will be, but random. Some seconds later Oma has "scanned" it. */
    override suspend fun invite(own: Boolean): String {
        if (family.value.run { members.none { it.id == OMA } && requests.none { it.id == OMA } }) scope.launch {
            delay(8_000)
            family.update { it.copy(requests = it.requests + Request(OMA, say("Oma", "Gran"), MAMA)) }
        }
        return "LEPORELLO:" + base45(Random.nextBytes(180))
    }

    override fun confirm(request: Request) = family.update { it.confirm(request) }

    override fun decline(request: Request) = family.update { it.decline(request) }

    override fun remove(person: Person) = family.update { it.remove(person) }

    override fun setAdmin(person: Person, admin: Boolean) = family.update { it.setAdmin(person, admin) }

    private val scope = CoroutineScope(Dispatchers.Default)

    override suspend fun preview(photo: Long): Bitmap = withContext(Dispatchers.Default) { draw(photo, 427, 320) }

    /** Every fifth original has not arrived yet and shows how loading looks. */
    override fun original(photo: Photo): Flow<Original> = flow {
        if (photo.id % 5 == 0L && loaded.add(photo.id)) for (step in 0..40) {
            emit(Original.Loading(step / 40f))
            delay(70)
        }
        emit(Original.Ready(draw(photo.id, photo.width / 2, photo.height / 2)))
    }.flowOn(Dispatchers.Default)

    private val loaded = mutableSetOf<Long>()
}

private const val OMA = 5L

private fun sampleTimeline(): List<Block> {
    val random = Random(1)
    var id = 0L
    fun photos(day: LocalDate, count: Int) = List(count) {
        Photo(++id, day.atTime(8, 0).plusMinutes(it * 17L), listOf(MAMA, PAPA, "Lina").random(random), isNew = id < 16, mayDelete = true, bytes = random.nextLong(2_800_000, 7_200_000), videoSeconds = if (random.nextInt(12) == 0) random.nextInt(8, 140) else null)
    }
    fun trip(album: Long, title: String, first: LocalDate, days: Int): Block.Trip {
        val photos = (0L until days).flatMap { photos(first.plusDays(it), random.nextInt(8, 40)) }
        return Block.Trip(album, title, photos[photos.size / 3].id, if (album == 1L) listOf(photos[0].copy(comments = 3)) + photos.drop(1) else photos)
    }
    fun singles(first: LocalDate, days: Int) = (days - 1L downTo 0).mapNotNull {
        photos(first.plusDays(it), (random.nextInt(9) - 3).coerceAtLeast(0)).takeIf(List<Photo>::isNotEmpty)?.let(Block::Single)
    }
    return buildList {
        addAll(singles(LocalDate.of(2026, 9, 1), 24))
        addAll(singles(LocalDate.of(2026, 8, 12), 16))
        add(trip(1, say("Tessin", "Ticino"), LocalDate.of(2026, 8, 4), 8))
        addAll(singles(LocalDate.of(2026, 7, 1), 30))
        add(trip(2, say("Omas 80.", "Gran's 80th"), LocalDate.of(2026, 6, 13), 1))
        addAll(singles(LocalDate.of(2026, 3, 1), 90))
        add(trip(3, say("Winter am See", "Winter at the lake"), LocalDate.of(2026, 2, 7), 7))
        addAll(singles(LocalDate.of(2025, 8, 1), 180))
        add(trip(4, say("Bretagne", "Brittany"), LocalDate.of(2025, 7, 6), 14))
        addAll(singles(LocalDate.of(2025, 1, 1), 180))
    }
}
