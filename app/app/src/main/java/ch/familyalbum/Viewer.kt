package ch.familyalbum

import android.app.Activity
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row as Line
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
fun Viewer(screen: Screen.Viewer, photos: List<Photo>, albums: List<Album>, family: Family, node: Node, previews: Previews, onSeen: (Long) -> Unit, back: () -> Unit, talk: Boolean = false) {
    val albumOf = remember(albums) { albums.filter { it.year == null }.flatMap { a -> a.photos.map { it.id to a } }.toMap() }
    val context = LocalContext.current
    val pager = rememberPagerState(photos.indexOfFirst { it.id == screen.photo }.coerceAtLeast(0)) { photos.size }
    val photo = photos[pager.currentPage.coerceAtMost(photos.lastIndex)]
    var controls by rememberSaveable { mutableStateOf(true) }
    var info by rememberSaveable { mutableStateOf(false) }
    var comments by rememberSaveable { mutableStateOf(talk) }
    var moving by rememberSaveable { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf(false) }
    var video by remember { mutableStateOf<Video?>(null) }
    LaunchedEffect(photo) { if (photo.id != screen.photo) onSeen(photo.id) }
    LightStatusIcons()

    Box(Modifier.fillMaxSize().background(Color.Black)) {
        HorizontalPager(pager, pageSpacing = 16.dp, key = { photos[it].id }) { page ->
            Page(photos[page], screen.album, page == pager.currentPage, node, previews, { video = it }, back) { controls = !controls }
        }
        val spatial = MaterialTheme.motionScheme.defaultSpatialSpec<androidx.compose.ui.unit.IntOffset>()
        val effects = MaterialTheme.motionScheme.defaultEffectsSpec<Float>()
        // White words stay readable on bright pictures.
        AnimatedVisibility(controls, Modifier.fillMaxWidth(), fadeIn(effects), fadeOut(effects)) { Shade(180, true) }
        if (video != null) AnimatedVisibility(controls, Modifier.fillMaxWidth().align(Alignment.BottomCenter), fadeIn(effects), fadeOut(effects)) { Shade(320, false) }
        AnimatedVisibility(controls, Modifier.safeDrawingPadding(), slideInVertically(spatial) { -it } + fadeIn(effects), slideOutVertically(spatial) { -it } + fadeOut(effects)) {
            Line(Modifier.padding(12.dp, 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                BackButton(back, Modifier)
                Column {
                    Text(date(photo.taken, "EEEE, d. MMMM y"), color = Color.White, style = MaterialTheme.typography.titleMediumEmphasized)
                    Text(listOfNotNull(photo.by, albumOf[photo.id]?.title).joinToString(" · "), color = Color.White.copy(alpha = .8f), style = MaterialTheme.typography.bodyMedium)
                }
            }
        }
        AnimatedVisibility(
            controls, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 16.dp),
            slideInVertically(spatial) { it } + fadeIn(effects), slideOutVertically(spatial) { it } + fadeOut(effects),
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
                video?.let { VideoControls(it, Modifier.padding(horizontal = 20.dp)) }
                HorizontalFloatingToolbar(true, Modifier.height(64.dp), colors = FloatingToolbarDefaults.vibrantFloatingToolbarColors()) {
                    Action(Icons.share, R.string.share) { context.share(listOf(photo)) }
                    if (Gallery.possible) Action(Icons.download, R.string.to_gallery) { Gallery.save(context, listOf(photo), node) }
                    BadgedBox({ if (photo.comments > 0) Badge { Text(photo.comments.toString()) } }, Modifier.align(Alignment.CenterVertically).padding(horizontal = 12.dp)) {
                        Action(Icons.comment, R.string.comments) { comments = true }
                    }
                    Action(Icons.info, R.string.info) { info = true }
                }
            }
        }
    }
    val album = albumOf[photo.id]
    // With the comments open it flies above them, that is a window of its own.
    if (!comments) Cheers(photo, family, node, Modifier.fillMaxSize())
    if (comments) Comments(photo, family, node) { comments = false }
    if (info) Sheet(null, { info = false }) {
        Facts(photo, album)
        WhoHas(photo, family, node)
        BigButton(stringResource(R.string.other_album), Modifier.padding(top = 12.dp), quiet = true) { info = false; moving = true }
        if (album != null && album.face != photo.id) BigButton(stringResource(R.string.as_cover), quiet = true) { info = false; node.setCover(photo.id) }
        if (photo.mayDelete) BigButton(stringResource(R.string.delete_all), quiet = true) { info = false; deleting = true }
    }
    if (moving) ChooseAlbum(
        pluralStringResource(R.plurals.move, 1, 1), listOf(photo.day), node, previews, { Box(Modifier.size(72.dp)) { Preview(photo.id, previews, null, RoundedCornerShape(16.dp)) } }, { moving = false },
    ) { if (it != album?.id) node.move(listOf(photo.id), it) }
    if (deleting) AskDelete(listOf(photo), node, { deleting = false }) { deleting = false; node.delete(listOf(photo.id)) }
}

@Composable
private fun Facts(photo: Photo, album: Album?) = Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
    val facts = listOf(
        R.string.taken to date(photo.taken, "d. MMMM y, HH:mm"),
        R.string.added_by to photo.by,
        R.string.album to (album?.title ?: stringResource(R.string.no_album)),
        R.string.size to "%.1f MB · %d × %d".format(photo.bytes / 1e6, photo.width, photo.height),
    )
    facts.forEachIndexed { i, (label, value) ->
        Line(
            Modifier.fillMaxWidth().clip(group(i, facts.size)).background(MaterialTheme.colorScheme.surfaceContainerHighest).padding(20.dp, 16.dp),
            Arrangement.SpaceBetween,
        ) {
            Text(stringResource(label), color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(value, style = MaterialTheme.typography.bodyLargeEmphasized)
        }
    }
}

/** Like the ticks of a messenger: who of the others has the picture. */
@Composable
private fun WhoHas(photo: Photo, family: Family, node: Node) {
    val has by produceState<Set<Long>?>(null, photo.id) {
        while (true) {
            value = node.whoHas(photo.id)
            delay(1_500)
        }
    }
    val others = family.members.filter { it.id != family.me }
    val there = has ?: return
    if (others.isEmpty()) return
    Text(
        stringResource(R.string.arrived_at, others.count { it.id in there }, others.size), Modifier.padding(8.dp, 20.dp, 8.dp, 8.dp).semantics { heading() },
        style = MaterialTheme.typography.titleMediumEmphasized,
    )
    others.sortedByDescending { it.id in there }.forEachIndexed { i, person ->
        Line(
            Modifier.fillMaxWidth().clip(group(i, others.size)).background(MaterialTheme.colorScheme.surfaceContainerHighest).padding(16.dp, 10.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
        ) {
            Face(person.id, person.name, 40.dp)
            Text(person.name, Modifier.weight(1f), style = MaterialTheme.typography.bodyLargeEmphasized)
            AnimatedContent(person.id in there, transitionSpec = { scaleIn() + fadeIn() togetherWith fadeOut() }) { done ->
                if (done) Icon(Icons.checks, stringResource(R.string.has_it), Modifier.size(28.dp), MaterialTheme.colorScheme.primary)
                else if (person.busy) LoadingIndicator(Modifier.size(32.dp))
                else Text(stringResource(R.string.not_yet), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

/**
 * Shows the original or, until it is complete, how far it is. The small preview is only seen
 * while the tile flies to its place, never as a substitute for the original.
 */
@Composable
private fun Page(photo: Photo, album: Long, current: Boolean, node: Node, previews: Previews, onVideo: (Video?) -> Unit, close: () -> Unit, onTap: () -> Unit) {
    val original by produceState<Original?>(null, photo.id) { node.original(photo).collect { value = it } }
    val flying = LocalScreen.current.transition.let { it.currentState != EnterExitState.Visible || it.targetState != EnterExitState.Visible }
    val scale = remember { Animatable(1f) }
    val move = remember { Animatable(Offset.Zero, Offset.VectorConverter) }
    val scope = rememberCoroutineScope()
    val spring = MaterialTheme.motionScheme.defaultSpatialSpec<Float>()
    val springMove = MaterialTheme.motionScheme.defaultSpatialSpec<Offset>()
    LaunchedEffect(current) { if (!current) { scale.snapTo(1f); move.snapTo(Offset.Zero) } }

    // Only the picture in the middle plays; swiping away stops it.
    val video = if (current && original == Original.Playable) remember(photo.id) { Video(photo, node) } else null
    if (video != null) DisposableEffect(video) {
        onVideo(video)
        onDispose { onVideo(null); video.close() }
    }
    // Pulling down puts the picture back to where it came from.
    var pulled by remember { mutableFloatStateOf(0f) }
    val far = with(LocalDensity.current) { 120.dp.toPx() }
    val pull = rememberDraggableState { pulled = (pulled + it).coerceAtLeast(0f) }

    Box(
        Modifier.fillMaxSize().draggable(pull, Orientation.Vertical, enabled = scale.value == 1f, onDragStopped = {
            if (pulled > far) close() else animate(pulled, 0f, animationSpec = spring) { value, _ -> pulled = value }
        }).pointerInput(Unit) {
            detectTapGestures(
                onDoubleTap = { at ->
                    val target = if (scale.value > 1f) 1f else 2.5f
                    val centre = Offset(size.width / 2f, size.height / 2f)
                    scope.launch { scale.animateTo(target, spring) }
                    scope.launch { move.animateTo(if (target == 1f) Offset.Zero else (centre - at) * (target - 1), springMove) }
                },
                onTap = { onTap() },
            )
        }.pointerInput(Unit) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                do {
                    val event = awaitPointerEvent()
                    // One finger on an unzoomed picture belongs to the pager.
                    if (event.changes.count { it.pressed } > 1 || scale.value > 1f) {
                        val zoom = event.calculateZoom()
                        val pan = event.calculatePan()
                        val at = event.calculateCentroid().takeIf { it != Offset.Unspecified } ?: Offset.Zero
                        val next = (scale.value * zoom).coerceIn(1f, 8f)
                        val from = at - Offset(size.width / 2f, size.height / 2f)
                        val limit = Offset(size.width * (next - 1) / 2, size.height * (next - 1) / 2)
                        val to = from + (move.value - from) * (next / scale.value) + pan
                        scope.launch {
                            scale.snapTo(next)
                            move.snapTo(Offset(to.x.coerceIn(-limit.x, limit.x), to.y.coerceIn(-limit.y, limit.y)))
                        }
                        event.changes.forEach { it.consume() }
                    }
                } while (event.changes.any { it.pressed })
            }
        },
        Alignment.Center,
    ) {
        val bitmap = (original as? Original.Ready)?.bitmap ?: previews.ready(photo.id).takeIf { flying }
        val place = Modifier.graphicsLayer {
            val shrink = 1 - (pulled / far / 12).coerceAtMost(.25f)
            scaleX = scale.value * shrink
            scaleY = scale.value * shrink
            translationX = move.value.x
            translationY = move.value.y + pulled
        }.aspectRatio(photo.width.toFloat() / photo.height).then(if (current) Modifier.shared(album to photo.id, RoundedCornerShape(12.dp)) else Modifier)
        if (bitmap != null) Image(remember(bitmap) { bitmap.asImageBitmap() }, stringResource(R.string.photo_on, date(photo.taken, "d. MMMM y")), place, contentScale = ContentScale.Crop)
        else when (val now = original) {
            null -> Opening()
            is Original.Loading -> Loading(now.progress)
            Original.Playable -> if (video != null && !video.broken) VideoPicture(video, place) else if (video != null) CannotShow()
            else -> CannotShow()
        }
    }
}

@Composable
private fun Shade(height: Int, top: Boolean) {
    val dark = Color.Black.copy(alpha = .65f)
    val colors = listOf(dark, dark.copy(alpha = .45f), Color.Transparent)
    Box(Modifier.fillMaxWidth().height(height.dp).background(Brush.verticalGradient(if (top) colors else colors.reversed())))
}

@Composable
private fun CannotShow() = Text(stringResource(R.string.cannot_show), Modifier.padding(40.dp), Color.White, textAlign = TextAlign.Center)

/** The original is here and only has to be opened, mostly faster than anybody notices. */
@Composable
private fun Opening() {
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(400)
        slow = true
    }
    if (slow) LoadingIndicator(Modifier.size(64.dp), MaterialTheme.colorScheme.primaryFixed)
}

@Composable
private fun Loading(progress: Float) = Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(20.dp)) {
    val shown by animateFloatAsState(progress, MaterialTheme.motionScheme.defaultEffectsSpec())
    Box(contentAlignment = Alignment.Center) {
        CircularWavyProgressIndicator({ shown }, Modifier.size(112.dp), MaterialTheme.colorScheme.primaryFixed, Color.White.copy(alpha = .2f))
        Text("${(progress * 100).toInt()} %", color = Color.White, style = MaterialTheme.typography.titleLargeEmphasized)
    }
    Text(stringResource(R.string.loading), color = Color.White.copy(alpha = .8f))
}

@Composable
fun LightStatusIcons() {
    val view = LocalView.current
    DisposableEffect(view) {
        val bars = WindowCompat.getInsetsController((view.context as Activity).window, view)
        val before = bars.isAppearanceLightStatusBars
        bars.isAppearanceLightStatusBars = false
        onDispose { bars.isAppearanceLightStatusBars = before }
    }
}
