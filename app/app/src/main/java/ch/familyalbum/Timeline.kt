package ch.familyalbum

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row as Line
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/** Lines of the list before the first picture: the cards. */
private const val HEAD = 1

/** A wide screen shows more pictures per line instead of bigger ones. */
fun columns(density: Int, width: Dp) = density * (width / 400.dp).roundToInt().coerceAtLeast(1)

@Composable
fun Timeline(blocks: List<Block>, previews: Previews, seen: Long?, selection: Selection, onSearch: () -> Unit, onPhoto: (Photo) -> Unit, cards: @Composable () -> Unit) = BoxWithConstraints {
    var density by rememberSaveable { mutableIntStateOf(3) }
    var open by rememberSaveable { mutableStateOf(emptyList<Long>()) }
    val columns = columns(density, maxWidth)
    val rows = remember(blocks, columns, open) { rows(blocks, columns, open.toSet()) }
    val list = rememberLazyListState()
    // Fingers or turning the phone: whatever changes the columns, the same photo stays at the top.
    var placed by rememberSaveable { mutableIntStateOf(columns) }
    if (placed != columns) {
        list.keepPlace(rows(blocks, placed, open.toSet()), rows)
        placed = columns
    }
    remember { seen?.also { list.reveal(rows, it, HEAD) } }
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val bar = TopAppBarDefaults.exitUntilCollapsedScrollBehavior(rememberTopAppBarState())

    fun change(by: Int) {
        val next = (density + by).coerceIn(2, 6)
        if (next == density) return
        density = next
        haptic.performHapticFeedback(HapticFeedbackType.SegmentTick)
    }

    Column(Modifier.fillMaxSize().nestedScroll(bar.nestedScrollConnection).pinch(::change)) {
        Title(stringResource(R.string.photos), bar) { IconButton(onSearch, IconButtonDefaults.shapes()) { Icon(Icons.search, stringResource(R.string.search)) } }
        LazyColumn(state = list, contentPadding = PaddingValues(bottom = 104.dp)) {
            item("cards") { cards() }
            itemsIndexed(rows, { _, row -> row.key }, { _, row -> row::class }) { index, row ->
                val moving = Modifier.animateItem(
                    tween(220, delayMillis = 160), MaterialTheme.motionScheme.defaultSpatialSpec(), MaterialTheme.motionScheme.fastEffectsSpec(),
                )
                when (row) {
                    is Row.Month -> Text(
                        date(row.month.atDay(1), "MMMM y"),
                        moving.padding(20.dp, 18.dp, 20.dp, 10.dp).semantics { heading() },
                        style = MaterialTheme.typography.titleLargeEmphasized,
                    )
                    is Row.Photos -> PhotoRow(
                        row.photos, columns, NONE, previews, selection, onPhoto,
                        if (row.trip) moving.page().padding(horizontal = 8.dp)
                        // Loose pictures after a trip must not look like a part of it.
                        else moving.padding(16.dp, if (rows.getOrNull(index - 1).let { it is Row.Trip || it is Row.End }) 20.dp else 0.dp, 16.dp, 0.dp),
                    )
                    is Row.Trip -> Trip(row.trip, row.open, previews, moving) {
                        // The title must not end up above the edge.
                        if (index + HEAD == list.firstVisibleItemIndex) scope.launch { list.animateScrollToItem(index + HEAD) }
                        open = if (row.open) open - row.trip.album else open + row.trip.album
                        haptic.performHapticFeedback(if (row.open) HapticFeedbackType.ToggleOff else HapticFeedbackType.ToggleOn)
                    }
                    is Row.Day -> DayLabel(row, moving.page().padding(12.dp, 8.dp))
                    is Row.End -> TripEnd(row.trip, moving)
                }
            }
        }
    }
}

@Composable
fun Title(text: String, bar: TopAppBarScrollBehavior, back: (() -> Unit)? = null, actions: @Composable RowScope.() -> Unit = {}) = LargeFlexibleTopAppBar(
    title = { Text(text, Modifier.semantics { heading() }) }, navigationIcon = { if (back != null) BackButton(back, Modifier.padding(horizontal = 8.dp)) else LocalSwitcher.current() }, actions = actions,
    colors = TopAppBarDefaults.topAppBarColors(MaterialTheme.colorScheme.background, MaterialTheme.colorScheme.background),
    scrollBehavior = bar,
)

@Composable
fun DayLabel(row: Row.Day, modifier: Modifier) = Text(
    date(row.day, "EEEE, d. MMMM"), modifier.semantics { heading() },
    color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelLargeEmphasized,
)

/** Coming back from the viewer after swiping: the last photo is in sight. */
fun LazyListState.reveal(rows: List<Row>, photo: Long, before: Int = 0) {
    val index = rows.indexOfFirst { row ->
        row is Row.Photos && row.photos.any { it.id == photo } || row is Row.Trip && !row.open && row.trip.photos.any { it.id == photo }
    }
    if (index >= 0) requestScrollToItem((index + before - 2).coerceAtLeast(0))
}

/** After a change of density the same photo stays at the top. */
private fun LazyListState.keepPlace(before: List<Row>, after: List<Row>) {
    val row = before.getOrNull(firstVisibleItemIndex - HEAD) ?: return
    val target = when (row) {
        is Row.Photos -> after.indexOfFirst { it is Row.Photos && row.photos.first() in it.photos }
        else -> after.indexOfFirst { it.key == row.key }
    }
    if (target >= 0) requestScrollToItem(target + HEAD, firstVisibleItemScrollOffset)
}

/** Two fingers change the density, one finger keeps scrolling. */
@Composable
private fun Modifier.pinch(change: (Int) -> Unit): Modifier {
    val latest by rememberUpdatedState(change)
    return pointerInput(Unit) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            var zoom = 1f
            do {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                if (event.changes.count { it.pressed } > 1) {
                    zoom *= event.calculateZoom()
                    if (zoom > 1.3f) { latest(-1); zoom = 1f }
                    if (zoom < 1 / 1.3f) { latest(1); zoom = 1f }
                    event.changes.forEach { it.consume() }
                }
            } while (event.changes.any { it.pressed })
        }
    }
}

/** A trip is a book: closed with its cover, open it unfolds in place. One composable, so it can morph. */
@Composable
private fun Trip(trip: Block.Trip, open: Boolean, previews: Previews, modifier: Modifier, toggle: () -> Unit) {
    val spatial = MaterialTheme.motionScheme.defaultSpatialSpec<Dp>()
    val side by animateDpAsState(if (open) 8.dp else 16.dp, spatial)
    val foot by animateDpAsState(if (open) 0.dp else 28.dp, spatial)
    val turn by animateFloatAsState(if (open) 180f else 0f, MaterialTheme.motionScheme.slowSpatialSpec())
    val press = rememberPress(28.dp, 44.dp)
    val low = foot.coerceAtLeast(0.dp)
    val shape = RoundedCornerShape(topStart = 8.dp, topEnd = press.corner, bottomEnd = low, bottomStart = low.coerceAtMost(8.dp))
    Column(
        modifier.padding(side.coerceAtLeast(0.dp), 10.dp, side.coerceAtLeast(0.dp), 0.dp).pressed(press).clip(shape)
            .clickable(press.source, null, onClickLabel = stringResource(if (open) R.string.close else R.string.open), onClick = toggle)
            .background(tint()).spine(12).padding(10.dp, 10.dp, 10.dp, 6.dp),
    ) {
        AnimatedVisibility(
            !open,
            enter = expandVertically(MaterialTheme.motionScheme.defaultSpatialSpec()) + fadeIn(MaterialTheme.motionScheme.defaultEffectsSpec()),
            exit = shrinkVertically(MaterialTheme.motionScheme.defaultSpatialSpec()) + fadeOut(MaterialTheme.motionScheme.fastEffectsSpec()),
        ) {
            Box(Modifier.fillMaxWidth().height(210.dp).padding(bottom = 6.dp)) {
                Preview(trip.cover, previews, null, RoundedCornerShape(topStart = 4.dp, topEnd = 20.dp, bottomEnd = 20.dp, bottomStart = 4.dp))
            }
        }
        Line(Modifier.padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.album), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLargeEmphasized)
                Text(trip.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineMediumEmphasized)
                Text(
                    "${range(trip.first, trip.last)} · ${pluralStringResource(R.plurals.pictures, trip.photos.size, trip.photos.size)}",
                    color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                )
            }
            // The badge turns, the arrow in it follows and ends up pointing the other way.
            Box(Modifier.rotate(turn).size(52.dp).background(MaterialTheme.colorScheme.primary, MaterialShapes.Cookie9Sided.toShape()), Alignment.Center) {
                Icon(Icons.down, null, tint = MaterialTheme.colorScheme.onPrimary)
            }
        }
    }
}

@Composable
private fun TripEnd(trip: Block.Trip, modifier: Modifier) {
    val colour = MaterialTheme.colorScheme.primary
    Line(
        modifier.page(RoundedCornerShape(bottomEnd = 28.dp, bottomStart = 8.dp)).padding(16.dp, 10.dp, 16.dp, 16.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        HorizontalDivider(Modifier.weight(1f), 2.dp, colour.copy(alpha = .35f))
        Text(stringResource(R.string.trip_end, trip.title), color = colour, style = MaterialTheme.typography.labelLargeEmphasized)
        HorizontalDivider(Modifier.weight(1f), 2.dp, colour.copy(alpha = .35f))
    }
}

@Composable
private fun tint() = MaterialTheme.colorScheme.primary.copy(alpha = .12f).compositeOver(MaterialTheme.colorScheme.background)

/** Tinted page of an open trip with the spine of the book at its edge. */
@Composable
private fun Modifier.page(shape: Shape = RoundedCornerShape(0.dp)): Modifier =
    fillMaxWidth().padding(horizontal = 8.dp).clip(shape).background(tint()).spine(12)

@Composable
private fun Modifier.spine(width: Int): Modifier {
    val colour = MaterialTheme.colorScheme.primary
    return drawBehind { drawRect(colour, size = Size(width.dp.toPx(), size.height)) }.padding(start = width.dp)
}
