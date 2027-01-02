package ch.familyalbum

import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.time.LocalDate
import kotlinx.coroutines.launch

/** With less than this the phone itself gets into trouble. */

/** Above the pictures: only what is worth knowing now, most urgent first and never more than one. */
@Composable
fun Cards(blocks: List<Block>, albums: List<Album>, family: Family, node: Node, previews: Previews, open: (Screen) -> Unit) = Layout(
    { Waiting(blocks, albums, family, node, previews, open) }, Modifier.padding(horizontal = 16.dp),
) { cards, room ->
    val card = cards.firstOrNull()?.measure(room)
    layout(card?.width ?: 0, card?.height ?: 0) { card?.place(0, 0) }
}

@Composable
private fun Waiting(blocks: List<Block>, albums: List<Album>, family: Family, node: Node, previews: Previews, open: (Screen) -> Unit) {
    val context = LocalContext.current
    val setup by node.setup.collectAsStateWithLifecycle()
    val adding by node.adding.collectAsStateWithLifecycle()
    val news by node.news.collectAsStateWithLifecycle()
    val connected by produceState(true) {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        value = manager.activeNetwork != null
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) { value = true }
            override fun onLost(network: Network) { value = manager.activeNetwork != null }
        }
        manager.registerDefaultNetworkCallback(callback)
        awaitDispose { manager.unregisterNetworkCallback(callback) }
    }
    val families by node.families.collectAsStateWithLifecycle()
    var clearing by rememberSaveable { mutableStateOf(false) }
    for (other in families) if (other.id != family.id) {
        if (other.fresh) Card(stringResource(R.string.let_in_now, other.name), stringResource(R.string.look_there)) { node.switchTo(other.id) }
        if (other.spent) Card(stringResource(R.string.spent), stringResource(R.string.spent_why, other.name), close = { node.forget(other.id) })
        else if (other.waiting) Card(stringResource(R.string.almost), stringResource(R.string.almost_why, other.name))
    }
    (setup as? Setup.Removed)?.let { Card(stringResource(R.string.removed_title, it.family), stringResource(R.string.removed_why)) { clearing = true } }
    val here = families.find { it.id == family.id }
    if (clearing) Leave(family, here, node) { clearing = false }
    here?.ends?.let { Card(stringResource(R.string.ends_title, family.name), pluralStringResource(R.plurals.ends_in, it, it) + " " + stringResource(R.string.ends_soon), picture = { Icon(Icons.info, null) }) }
    val saving by Gallery.state.collectAsStateWithLifecycle()
    saving?.takeIf { it.total > 1 }?.let { Card(stringResource(R.string.saving, it.done, it.total), null, picture = { CircularWavyProgressIndicator({ it.done / it.total.toFloat() }) }) }
    adding?.let {
        Card(
            if (it.done < it.total) pluralStringResource(R.plurals.adding, it.total, it.done, it.total) else stringResource(R.string.added),
            if (it.failed > 0) pluralStringResource(R.plurals.not_added, it.failed, it.failed) else null,
            picture = { CircularWavyProgressIndicator({ it.done.toFloat() / it.total }) },
        )
    }
    UpdateCard()
    if (free(context) < LITTLE) Card(stringResource(R.string.almost_full), stringResource(R.string.almost_full_why), picture = { Icon(Icons.phone, null) }) { open(Screen.Storage) }
    if (!connected) Card(stringResource(R.string.no_net), stringResource(R.string.no_net_why), picture = { Icon(Icons.info, null) })

    for (album in albums.shown()) for ((day, text) in listOf<Pair<LocalDate?, Text?>>(null to album.text) + album.days.toList()) if (text?.before != null) Card(
        stringResource(R.string.text_changed, text.by), stringResource(R.string.look_changes), picture = { AlbumFace(album, previews) }, close = { node.textSeen(album.id, day) },
    ) { open(Screen.Changes(album.id, day)) }

    // One look at it all, because putting it away counts for everything that is new. Whoever was removed has no use for it.
    class New(val title: String, val text: String?, val photo: Photo? = null)
    val joined = news.filterIsInstance<News.Joined>()
    val several = if (joined.size < 2) null else New(stringResource(R.string.joined, joined.take(3).joinToString(", ") { it.name } + if (joined.size > 3) " …" else ""), null)
    val people = if (setup is Setup.Removed) emptyList() else listOfNotNull(several) + news.filter { several == null || it !is News.Joined }.map { item ->
        when (item) {
            is News.Joined -> New(stringResource(R.string.joined, item.name), item.invitedBy?.let { stringResource(R.string.invited_by, it) })
            is News.NewDevice -> New(stringResource(R.string.new_device, item.name), stringResource(R.string.new_device_why))
            is News.Removed -> New(if (item.by == item.name) stringResource(R.string.has_left, item.name) else stringResource(R.string.was_removed, item.by, item.name), null)
        }
    }
    val new = remember(blocks) { blocks.photos().filter { it.isNew } }
    val pictures = if (new.isEmpty()) null else New(
        stringResource(R.string.new_pictures),
        pluralStringResource(R.plurals.pictures_from, new.size, new.size, new.map { it.by }.distinct().let { if (it.size < 2) it.first() else stringResource(R.string.and, it.dropLast(1).joinToString(", "), it.last()) }),
        new.first(),
    )
    val said = remember(blocks) { blocks.photos().filter { it.said != null } }
    val comments = said.firstOrNull()?.let { photo ->
        val words = if (said.size == 1) "${photo.said!!.by}: ${photo.said.text}" else said.mapNotNull { it.said?.by }.distinct().joinToString(", ")
        New(pluralStringResource(R.plurals.new_comments, said.size, said.size), words, photo)
    }
    val all = people + listOfNotNull(pictures, comments)
    if (all.isNotEmpty()) {
        val photo = all.firstNotNullOfOrNull { it.photo }
        val only = all.singleOrNull()
        // Somebody new gives the card its title, then the rest needs no second one.
        val first = people.firstOrNull()
        Card(
            only?.title ?: first?.title ?: stringResource(R.string.new_pictures),
            if (only != null) only.text else all.filter { it !== first }.joinToString("\n") { if (it === pictures || it === comments) it.text!! else it.title },
            picture = { if (photo == null) Icon(Icons.family, null) else Box(Modifier.size(56.dp)) { Preview(photo.id, previews, null, RoundedCornerShape(16.dp)) } },
            close = node::seen, onClick = photo?.let { { open(Screen.New) } },
        )
    }

    TripCard(node, previews)
}

@Composable
private fun UpdateCard() {
    val context = LocalContext.current
    val state by Update.state.collectAsStateWithLifecycle()
    (state as? Update.State.Confirm)?.let { now ->
        LaunchedEffect(now) {
            Update.offer()
            context.startActivity(now.question)
        }
    }
    val ready = { if (Update.allowed(context)) Update.start(context) else context.startActivity(Update.permissionPage(context)) }
    when (val now = state) {
        is Update.State.Offered -> Card(stringResource(R.string.new_version, now.version), stringResource(if (Update.allowed(context)) R.string.update_now else R.string.update_allow), picture = { Icon(Icons.download, null) }, onClick = ready)
        is Update.State.Loading -> Card(stringResource(R.string.updating), null, picture = { CircularWavyProgressIndicator({ now.progress }) })
        Update.State.Installing -> Card(stringResource(R.string.updating), null, picture = { CircularWavyProgressIndicator() })
        Update.State.Failed -> Card(stringResource(R.string.update_failed), stringResource(R.string.try_again), picture = { Icon(Icons.info, null) }, onClick = ready)
        else -> Unit
    }
}

/** Many pictures on days in a row without an album look like a trip. */
@Composable
private fun TripCard(node: Node, previews: Previews) {
    // Here single means without an album, so not as the timeline shows it.
    val blocks by node.timeline.collectAsStateWithLifecycle()
    val prefs = Prefs(LocalContext.current)
    val scope = rememberCoroutineScope()
    var declined by remember { mutableLongStateOf(prefs.noTrip) }
    var naming by rememberSaveable { mutableStateOf(false) }
    val photos = remember(blocks) { trip(blocks, LocalDate.now()) } ?: return
    if (declined == photos.first().day.toEpochDay()) return
    fun away() {
        declined = photos.first().day.toEpochDay()
        prefs.noTrip = declined
    }
    val span = "${range(photos.first().day, photos.last().day)} · ${pluralStringResource(R.plurals.pictures, photos.size, photos.size)}"
    Card(stringResource(R.string.make_album), span, picture = { Box(Modifier.size(56.dp)) { Preview(photos[photos.size / 3].id, previews, null, RoundedCornerShape(16.dp)) } }, close = ::away) { naming = true }
    if (naming) {
        var name by rememberSaveable { mutableStateOf("") }
        val create = {
            if (name.isNotBlank()) {
                naming = false
                scope.launch { node.newAlbum(name.trim())?.let { album -> node.move(photos.map { it.id }, album) } }
            }
        }
        Sheet(stringResource(R.string.new_album), { naming = false }) {
            NameField(name, stringResource(R.string.album_name), focused = true, onDone = { create() }) { name = it }
            androidx.compose.material3.Text(span, Modifier.padding(16.dp, 4.dp), MaterialTheme.colorScheme.onSurfaceVariant)
            BigButton(stringResource(R.string.create_album), Modifier.padding(top = 12.dp), enabled = name.isNotBlank()) { create() }
        }
    }
}

/** At least two days in a row with many pictures each, not longer than three months ago. */
fun trip(blocks: List<Block>, today: LocalDate): List<Photo>? {
    val days = blocks.filterIsInstance<Block.Single>().map { it.photos }.filter { it.size >= 8 && it.first().day > today.minusMonths(3) }.sortedBy { it.first().day }
    var run = emptyList<List<Photo>>()
    var best: List<Photo>? = null
    for (day in days) {
        run = if (run.isNotEmpty() && run.last().first().day.plusDays(1) == day.first().day) run + listOf(day) else listOf(day)
        if (run.size >= 2 && run.sumOf { it.size } >= 25) best = run.flatten()
    }
    return best
}
