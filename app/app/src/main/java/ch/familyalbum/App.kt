package ch.familyalbum

import android.net.Uri
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.core.SeekableTransitionState
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.LargeFloatingActionButton
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ShortNavigationBar
import androidx.compose.material3.ShortNavigationBarItem
import androidx.compose.material3.Text
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.WideNavigationRail
import androidx.compose.material3.WideNavigationRailDefaults
import androidx.compose.material3.WideNavigationRailItem
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.time.Instant
import java.time.LocalDate
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch

/** Where the family is in the app. [NONE] stands for "the whole timeline". */
sealed interface Screen {
    data object Home : Screen
    data class Album(val album: Long) : Screen
    data class Viewer(val photo: Long, val album: Long) : Screen

    /** [own] is for a further device of the same person. */
    data class Invite(val own: Boolean) : Screen
    data object Settings : Screen
    data object Storage : Screen
    data object Devices : Screen
    data object Bin : Screen
    data object About : Screen
    data object Support : Screen
    data object Search : Screen
    data object New : Screen
    data object Found : Screen
    data object Join : Screen
    data class Export(val album: Long) : Screen
    data class Book(val album: Long) : Screen
    data class Changes(val album: Long, val day: LocalDate?) : Screen
}

const val NONE = -1L

private val plain = listOf(Screen.Home, Screen.Settings, Screen.Storage, Screen.Devices, Screen.Bin, Screen.About, Screen.Support, Screen.Search, Screen.New, Screen.Found, Screen.Join)

private val stackSaver = listSaver<SnapshotStateList<Screen>, Long>(
    save = { stack ->
        stack.flatMap {
            when (it) {
                is Screen.Album -> listOf(100L, it.album, 0L)
                is Screen.Viewer -> listOf(101L, it.photo, it.album)
                is Screen.Invite -> listOf(102L, if (it.own) 1L else 0L, 0L)
                is Screen.Export -> listOf(103L, it.album, 0L)
                is Screen.Book -> listOf(105L, it.album, 0L)
                is Screen.Changes -> listOf(104L, it.album, it.day?.toEpochDay() ?: Long.MIN_VALUE)
                else -> listOf(plain.indexOf(it).toLong(), 0L, 0L)
            }
        }
    },
    restore = { saved ->
        mutableStateListOf<Screen>().apply {
            saved.chunked(3).forEach { (kind, a, b) ->
                add(
                    when (kind) {
                        100L -> Screen.Album(a)
                        101L -> Screen.Viewer(a, b)
                        102L -> Screen.Invite(a == 1L)
                        103L -> Screen.Export(a)
                        105L -> Screen.Book(a)
                        104L -> Screen.Changes(a, b.takeIf { it != Long.MIN_VALUE }?.let(LocalDate::ofEpochDay))
                        else -> plain[kind.toInt()]
                    },
                )
            }
        }
    },
)

val LocalShared = compositionLocalOf<SharedTransitionScope> { error("outside of App") }
val LocalScreen = compositionLocalOf<AnimatedVisibilityScope> { error("outside of App") }

/** The same picture on two screens: it flies from one place to the other instead of being swapped. */
@Composable
fun Modifier.shared(key: Any, shape: Shape): Modifier = with(LocalShared.current) {
    val spring = MaterialTheme.motionScheme.defaultSpatialSpec<Rect>()
    sharedElement(
        rememberSharedContentState(key),
        LocalScreen.current,
        boundsTransform = { _, _ -> spring },
        clipInOverlayDuringTransition = OverlayClip(shape),
    )
}

/** A surface that turns into another one with different content, like the button that becomes a ticket. */
@Composable
fun Modifier.morphing(key: Any, shape: Shape): Modifier = with(LocalShared.current) {
    val spring = MaterialTheme.motionScheme.defaultSpatialSpec<Rect>()
    sharedBounds(rememberSharedContentState(key), LocalScreen.current, boundsTransform = { _, _ -> spring }, clipInOverlayDuringTransition = OverlayClip(shape))
}

@Composable
internal fun App(node: Node, id: Long, incoming: Incoming, page: MutableState<Page>) {
    val albums by node.albums.collectAsStateWithLifecycle()
    val ordered by node.timeline.collectAsStateWithLifecycle()
    val blocks = remember(ordered) { spread(ordered) }
    val family by node.family.collectAsStateWithLifecycle()
    val previews = remember(node) { Previews(node) }
    val faces = rememberFaces(family, node)
    val stack = rememberSaveable(saver = stackSaver) { mutableStateListOf(Screen.Home) }
    val top = stack.last()
    val state = remember { SeekableTransitionState(top) }
    val holder = rememberSaveableStateHolder()
    val scope = rememberCoroutineScope()
    // The photo the viewer shows now, so the lists can bring it into view on the way back.
    var seen by remember { mutableStateOf<Long?>(null) }
    // What the viewer goes through if it is neither the timeline nor an album.
    var picked by rememberSaveable { mutableStateOf(longArrayOf()) }
    val isAdmin = family.self.role != Role.Member
    // The viewer opens with the comments of this one.
    var talk by remember { mutableStateOf<Long?>(null) }
    AskForNotices(family.members.size > 1)

    LaunchedEffect(top) { state.animateTo(top) }
    PredictiveBackHandler(stack.size > 1) { progress ->
        val before = stack[stack.lastIndex - 1]
        try {
            progress.collect { state.seekTo(it.progress, before) }
            holder.removeState(stack.removeAt(stack.lastIndex).toString())
        } catch (e: CancellationException) {
            scope.launch { state.animateTo(stack.last()) }
            throw e
        }
    }
    fun back() {
        if (stack.size > 1) holder.removeState(stack.removeAt(stack.lastIndex).toString())
    }
    fun show(photo: Photo, album: Long) {
        if (stack.last() is Screen.Viewer) return
        seen = null
        stack += Screen.Viewer(photo.id, album)
    }
    fun open(screen: Screen) {
        if (stack.last() != screen) stack += screen
    }
    LaunchedEffect(incoming.toFamily) {
        val to = incoming.toFamily ?: return@LaunchedEffect
        if (to != id) return@LaunchedEffect node.switchTo(to)
        while (stack.size > 1) back()
        incoming.photo?.let { photo ->
            talk = photo
            stack += Screen.Viewer(photo, NONE)
            incoming.photo = null
            incoming.toFamily = null
        }
    }

    incoming.files.takeIf { it.isNotEmpty() }?.let { files -> Add(files, node, previews) { incoming.files = emptyList() } }
    // The head has to decide before anything else; only opening the app does not stop a takeover.
    TakeoverQuestion(family, node)
    RequestQuestion(node)

    SharedTransitionLayout(Modifier.background(MaterialTheme.colorScheme.background)) {
        val effects = MaterialTheme.motionScheme.defaultEffectsSpec<Float>()
        rememberTransition(state).AnimatedContent(
            transitionSpec = {
                val deeper = depth(targetState) > depth(initialState)
                (if (deeper) fadeIn(effects) togetherWith ExitTransition.KeepUntilTransitionsFinished else EnterTransition.None togetherWith fadeOut(effects))
                    .apply { targetContentZIndex = depth(targetState) }
            },
        ) { screen ->
            CompositionLocalProvider(LocalShared provides this@SharedTransitionLayout, LocalScreen provides this, LocalFaces provides faces) {
                holder.SaveableStateProvider(screen.toString()) {
                    when (screen) {
                        Screen.Home -> Home(page, id, blocks, albums, family, node, previews, seen, incoming, ::open) { show(it, NONE) }
                        is Screen.Invite -> Invite(family, node, screen.own, ::back)
                        is Screen.Album -> albums.find { it.id == screen.album }?.let { album ->
                            AlbumPage(album, node, previews, seen, ::open, { show(it, album.id) }, ::back)
                        }
                        is Screen.Viewer -> {
                            val all = remember(blocks) { blocks.photos() }
                            val photos = when (screen.album) {
                                NONE -> all
                                LIST -> remember(all, picked) { all.associateBy { it.id }.let { byId -> picked.toList().mapNotNull(byId::get) } }
                                else -> albums.find { it.id == screen.album }?.photos.orEmpty()
                            }
                            // Deleted while somebody was looking at it.
                            if (photos.isEmpty()) LaunchedEffect(Unit) { back() } else Viewer(screen, photos, albums, family, node, previews, { seen = it }, ::back, talk == screen.photo)
                        }
                        Screen.Settings -> SettingsPage(family, albums, node, ::open, ::back)
                        Screen.Storage -> StoragePage(albums, node, previews, ::back)
                        Screen.Devices -> DevicesPage(family, node, { open(Screen.Invite(true)) }, ::back)
                        Screen.Bin -> BinPage(albums, isAdmin, node, previews, ::back)
                        Screen.About -> AboutPage(::back)
                        Screen.Support -> SupportPage(::back)
                        Screen.Found -> MaterialTheme(LocalPhone.current) { FoundFurther(family.self, node, ::back) }
                        Screen.Join -> MaterialTheme(LocalPhone.current) { JoinFurther(family.self, node, ::back) }
                        Screen.Search -> Search(remember(blocks) { blocks.photos() }, albums, family, previews, seen, { open(Screen.Album(it)) }, { photo, list -> picked = list.map { it.id }.toLongArray(); show(photo, LIST) }, ::back)
                        Screen.New -> {
                            // Stays as it was when opened, although looking at it makes it old.
                            var ids by rememberSaveable { mutableStateOf<LongArray?>(null) }
                            val all = remember(blocks) { blocks.photos() }
                            LaunchedEffect(Unit) {
                                if (ids == null) ids = all.filter { it.isNew || it.said != null }.map { it.id }.toLongArray()
                                node.seen()
                            }
                            val shown = remember(all, ids) { ids?.toSet()?.let { set -> all.filter { it.id in set } }.orEmpty() }
                            NewPictures(shown, albums, previews, { photo, list -> picked = list.map { it.id }.toLongArray(); show(photo, LIST) }, ::back)
                        }
                        is Screen.Export -> albums.find { it.id == screen.album }?.let { ExportPage(it, node, { open(Screen.Book(it.id)) }, ::back) }
                        is Screen.Book -> albums.find { it.id == screen.album }?.let { BookPage(it, node, previews, ::back) }
                        is Screen.Changes -> albums.find { it.id == screen.album }?.let { ChangesPage(it, screen.day, node, ::back) }
                    }
                }
            }
        }
    }
}

private fun depth(screen: Screen) = when (screen) {
    Screen.Home -> 0f
    Screen.Settings, Screen.Search, Screen.New -> 1f
    is Screen.Album -> 2f
    is Screen.Viewer -> 4f
    is Screen.Book -> 5f
    else -> 3f
}

internal enum class Page(val title: Int, val icon: ImageVector) {
    Photos(R.string.photos, Icons.photos),
    Albums(R.string.albums, Icons.albums),
    Family(R.string.family, Icons.family),
}

/** What came from outside: pictures from another app, or a tap on a notification. */
class Incoming {
    var files by mutableStateOf(emptyList<Uri>())
    var toFamily by mutableStateOf<Long?>(null)

    /** With [toFamily]: the picture somebody wrote about. */
    var photo by mutableStateOf<Long?>(null)
}

@Composable
private fun Home(
    on: MutableState<Page>,
    id: Long, blocks: List<Block>, albums: List<Album>, family: Family, node: Node, previews: Previews, seen: Long?, incoming: Incoming, open: (Screen) -> Unit, onPhoto: (Photo) -> Unit,
) {
    var page by on
    LaunchedEffect(incoming.toFamily) {
        if (incoming.toFamily == id && incoming.photo == null) {
            page = Page.Family
            incoming.toFamily = null
        }
    }
    val selection = rememberSaveable(saver = Selection.saver) { Selection() }
    val picker = rememberLauncherForActivityResult(PickOriginals()) { incoming.files = it }
    val add = { picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageAndVideo)) }
    val holder = rememberSaveableStateHolder()
    var choosing by rememberSaveable { mutableStateOf(false) }
    if (choosing) Families(id, node, { choosing = false }, open)
    val content = @Composable { modifier: Modifier ->
        val effects = MaterialTheme.motionScheme.defaultEffectsSpec<Float>()
        val spatial = MaterialTheme.motionScheme.defaultSpatialSpec<Float>()
        AnimatedContent(page, modifier, { (fadeIn(effects) + scaleIn(spatial, .94f)) togetherWith fadeOut(effects) }) { shown ->
            holder.SaveableStateProvider(shown) {
                when (shown) {
                    Page.Photos -> Box(Modifier.fillMaxSize()) {
                        val adding by node.adding.collectAsStateWithLifecycle()
                        val setup by node.setup.collectAsStateWithLifecycle()
                        if (blocks.isEmpty() && adding == null) Column {
                            Title(stringResource(R.string.photos), TopAppBarDefaults.exitUntilCollapsedScrollBehavior(rememberTopAppBarState()))
                            Cards(blocks, albums, family, node, previews, open)
                            // An album is known before its first picture has arrived. But it may as well be empty.
                            if (albums.any { it.deleted == null && it.away == null } && family.expects(Instant.now())) Empty(stringResource(R.string.soon), stringResource(R.string.coming)) {
                                if (setup !is Setup.Removed) BigButton(stringResource(R.string.add_pictures), onClick = add)
                            }
                            else if (setup !is Setup.Removed) Empty(stringResource(R.string.empty_title), stringResource(R.string.empty_why)) {
                                BigButton(stringResource(R.string.add_pictures), onClick = add)
                                BigButton(stringResource(R.string.invite), quiet = true) { open(Screen.Invite(false)) }
                            }
                        } else {
                            Timeline(blocks, previews, seen, selection, { open(Screen.Search) }, onPhoto) { Cards(blocks, albums, family, node, previews, open) }
                            if (!selection.active && setup !is Setup.Removed) AddButton(Modifier.align(Alignment.BottomEnd).padding(20.dp), add)
                            SelectionBar(selection, remember(blocks) { blocks.photos() }, node, previews, Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp))
                        }
                        if (!selection.active) {
                            // With several families the name of this one is on the left and the search on the right.
                            val several = node.families.collectAsStateWithLifecycle().value.size > 1
                            Together(family, several, Modifier.align(if (several) Alignment.TopEnd else Alignment.TopCenter).statusBarsPadding().padding(top = 7.dp, end = if (several) 56.dp else 0.dp))
                        }
                    }
                    Page.Albums -> Albums(albums, previews, { node.fetch(it.id) }) { open(Screen.Album(it)) }
                    Page.Family -> FamilyPage(family, node, { open(Screen.Settings) }, { choosing = true }) { open(Screen.Invite(false)) }
                }
            }
        }
    }
    val families by node.families.collectAsStateWithLifecycle()
    val colours = if (families.size < 2) MaterialTheme.colorScheme else shade(families.find { it.id == id }?.shade ?: 0)
    // A dot on "Family" while someone waits for this admin.
    val icon = @Composable { shown: Page ->
        BadgedBox({ if (shown == Page.Family && family.requests.any(family::canAnswer)) Badge() }) { Icon(shown.icon, null) }
    }
    CompositionLocalProvider(LocalSwitcher provides { Switcher(id, node) { choosing = true } }) { BoxWithConstraints(Modifier.background(MaterialTheme.colorScheme.background)) {
        val wide = maxWidth > maxHeight
        // One place for the content in both layouts, otherwise turning the phone would forget everything.
        Row {
            if (wide) MaterialTheme(colours) { WideNavigationRail(colors = WideNavigationRailDefaults.colors(containerColor = colours.surfaceContainer)) {
                Page.entries.forEach {
                    WideNavigationRailItem(it == page, { page = it }, { icon(it) }, { Text(stringResource(it.title)) }, railExpanded = false)
                }
            } }
            Column(Modifier.weight(1f).then(if (wide) Modifier.consumeWindowInsets(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)) else Modifier)) {
                content(Modifier.weight(1f))
                if (!wide) MaterialTheme(colours) { ShortNavigationBar(Modifier.clip(RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp))) {
                    Page.entries.forEach {
                        ShortNavigationBarItem(it == page, { page = it }, { icon(it) }, { Text(stringResource(it.title)) })
                    }
                } }
            }
        }
    } }
}

@Composable
fun AddButton(modifier: Modifier, add: () -> Unit) =
    LargeFloatingActionButton(add, modifier, shape = MaterialShapes.Cookie9Sided.toShape(), containerColor = MaterialTheme.colorScheme.primary) {
        Icon(Icons.plus, stringResource(R.string.add_pictures), Modifier.size(32.dp))
    }
