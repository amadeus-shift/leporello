package ch.familyalbum

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.time.LocalDate

private val scrim = Brush.verticalGradient(0f to Color.Transparent, 1f to Color.Black.copy(alpha = .72f))

/** For albums that are not on this phone. */
val grey = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) })

@Composable
fun Albums(all: List<Album>, previews: Previews, onFetch: (Album) -> Unit, onAlbum: (Long) -> Unit) {
    val albums = remember(all) { all.shown().sortedByDescending { it.last ?: LocalDate.MAX } }
    val bar = TopAppBarDefaults.exitUntilCollapsedScrollBehavior(rememberTopAppBarState())
    var fetching by remember { mutableStateOf<Album?>(null) }
    Column(Modifier.fillMaxSize().nestedScroll(bar.nestedScrollConnection)) {
        Title(stringResource(R.string.albums), bar)
        if (albums.isEmpty()) return@Column Empty(stringResource(R.string.no_albums), stringResource(R.string.no_albums_why)) {}
        LazyVerticalGrid(
            GridCells.Fixed(2), contentPadding = PaddingValues(12.dp, 4.dp, 12.dp, 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // The newest is large; a single one left over at the end fills its line.
            fun wide(i: Int) = i == 0 || i == albums.lastIndex && i % 2 == 1
            itemsIndexed(albums, { _, album -> album.id }, { i, _ -> GridItemSpan(if (wide(i)) 2 else 1) }) { i, album ->
                Cover(album, previews, if (i == 0) 280.dp else 210.dp, wide(i)) { if (album.away != null) fetching = album else onAlbum(album.id) }
            }
        }
    }
    fetching?.let { album ->
        Ask(stringResource(R.string.fetch_ask, album.title), stringResource(R.string.fetch_why, size(album.bytes)), stringResource(R.string.fetch), danger = false, onNo = { fetching = null }) {
            onFetch(album)
            fetching = null
        }
    }
}

@Composable
private fun Cover(album: Album, previews: Previews, height: Dp, wide: Boolean, onClick: () -> Unit) {
    val press = rememberPress(32.dp, 64.dp)
    val shape = RoundedCornerShape(press.corner)
    Box(Modifier.fillMaxWidth().height(height).pressed(press).clickable(press.source, null, onClick = onClick)) {
        val away = album.away
        if (away?.cover != null) Image(remember(away) { away.cover.asImageBitmap() }, null, Modifier.fillMaxSize().clip(shape), contentScale = ContentScale.Crop, colorFilter = grey)
        else album.face?.let { Preview(it, previews, null, shape, Modifier.shared("cover" to album.id, shape)) }
            ?: Box(Modifier.fillMaxSize().clip(shape).background(MaterialTheme.colorScheme.tertiary))
        val below = when {
            away != null -> stringResource(R.string.not_here, size(album.bytes))
            album.leaving -> stringResource(R.string.leaving)
            else -> album.last?.let { date(it, "MMMM y") } ?: stringResource(R.string.empty)
        }
        Caption(
            album.title, below, if (wide) MaterialTheme.typography.headlineLargeEmphasized else MaterialTheme.typography.titleLargeEmphasized,
            Modifier.align(Alignment.BottomStart).background(scrim, RoundedCornerShape(bottomStart = press.corner, bottomEnd = press.corner)).padding(20.dp, 40.dp, 20.dp, 18.dp),
        )
    }
}

@Composable
private fun Caption(title: String, below: String, style: TextStyle, modifier: Modifier) = Column(modifier.fillMaxWidth()) {
    Text(title, color = Color.White, style = style)
    Text(below, color = Color.White.copy(alpha = .85f), style = MaterialTheme.typography.bodyMedium)
}

/** Nothing here yet, and what to do about it. */
@Composable
fun Empty(title: String, why: String, actions: @Composable () -> Unit) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val words: @Composable () -> Unit = {
        Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineMediumEmphasized, textAlign = TextAlign.Center)
        Text(why, Modifier.padding(top = 6.dp, bottom = 24.dp), MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
        actions()
    }
    val sign: @Composable () -> Unit = {
        Box(Modifier.size(132.dp).background(MaterialTheme.colorScheme.primaryContainer, androidx.compose.material3.MaterialShapes.Cookie12Sided.toShape()), Alignment.Center) {
            Icon(Icons.photos, null, Modifier.size(52.dp), MaterialTheme.colorScheme.onPrimaryContainer)
        }
    }
    // A phone lying on its side has no room below, but plenty beside.
    if (maxHeight < 440.dp && maxWidth > 520.dp) Row(Modifier.fillMaxSize().padding(horizontal = 32.dp), Arrangement.spacedBy(40.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
        sign()
        Column(Modifier.widthIn(max = 380.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 16.dp), Arrangement.Center, Alignment.CenterHorizontally) { words() }
    } else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(32.dp, 0.dp, 32.dp, 48.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        sign()
        Spacer(Modifier.height(24.dp))
        words()
    }
}

@Composable
fun AlbumPage(album: Album, node: Node, previews: Previews, seen: Long?, open: (Screen) -> Unit, onPhoto: (Photo) -> Unit, back: () -> Unit) =
    BoxWithConstraints(Modifier.background(MaterialTheme.colorScheme.background)) {
        val columns = columns(3, maxWidth)
        val rows = remember(album.photos, columns) { albumRows(album.id, album.photos, columns) }
        val list = rememberLazyListState()
        remember { seen?.also { list.reveal(rows, it, before = 2) } }
        val hero = minOf(400.dp, maxHeight * .6f)
        val selection = rememberSaveable(saver = Selection.saver) { Selection() }
        var menu by rememberSaveable { mutableStateOf(false) }
        // The day whose text is being written; the album itself has none.
        var writing by remember { mutableStateOf<Writing?>(null) }
        LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(bottom = 104.dp)) {
            item("cover") {
                Box(Modifier.fillMaxWidth().height(hero).clipToBounds().background(MaterialTheme.colorScheme.tertiary)) {
                    album.face?.let {
                        Preview(
                            it, previews, null, RoundedCornerShape(0.dp),
                            Modifier.shared("cover" to album.id, RoundedCornerShape(32.dp))
                                .graphicsLayer { if (list.firstVisibleItemIndex == 0) translationY = list.firstVisibleItemScrollOffset * .4f },
                        )
                    }
                    Caption(
                        album.title,
                        listOfNotNull(album.first?.let { range(it, album.last!!) }, pluralStringResource(R.plurals.pictures, album.count, album.count)).joinToString(" · "),
                        MaterialTheme.typography.displayMediumEmphasized, Modifier.align(Alignment.BottomStart).background(scrim).padding(20.dp, 80.dp, 20.dp, 20.dp),
                    )
                }
            }
            item("text") {
                Column(Modifier.padding(20.dp, 12.dp, 8.dp, 0.dp)) {
                    if (album.text?.text.isNullOrEmpty()) TextButton({ writing = Writing(null) }) { Text(stringResource(R.string.write_text)) }
                    else Row {
                        Text(album.text!!.text, Modifier.weight(1f).padding(top = 8.dp), style = MaterialTheme.typography.bodyLarge)
                        Pencil { writing = Writing(null) }
                    }
                    Changed(album.text) { open(Screen.Changes(album.id, null)) }
                }
            }
            items(rows, { it.key }, { it::class }) { row ->
                if (row is Row.Day) Column(Modifier.padding(20.dp, 14.dp, 8.dp, 8.dp)) {
                    val text = album.days[row.day]
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        DayLabel(row, Modifier.weight(1f))
                        Pencil { writing = Writing(row.day) }
                    }
                    if (!text?.text.isNullOrEmpty()) Text(text!!.text, Modifier.padding(end = 12.dp, bottom = 4.dp), style = MaterialTheme.typography.bodyLarge)
                    Changed(text) { open(Screen.Changes(album.id, row.day)) }
                }
                if (row is Row.Photos) PhotoRow(row.photos, columns, album.id, previews, selection, onPhoto, Modifier.padding(horizontal = 16.dp))
            }
        }
        // Once the cover is gone, the clock stays readable above the pictures.
        val scrolled by remember { derivedStateOf { list.firstVisibleItemIndex > 0 } }
        AnimatedVisibility(scrolled, enter = fadeIn(), exit = fadeOut()) {
            Spacer(Modifier.fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars).background(MaterialTheme.colorScheme.background.copy(alpha = .85f)))
        }
        Row(Modifier.fillMaxWidth().statusBarsPadding().padding(12.dp, 4.dp), Arrangement.SpaceBetween) {
            BackButton(back, Modifier)
            FilledTonalIconButton({ menu = true }, IconButtonDefaults.shapes()) { Icon(Icons.more, stringResource(R.string.more)) }
        }
        val setup by node.setup.collectAsStateWithLifecycle()
        // Whoever adds from here means this album.
        val picker = rememberLauncherForActivityResult(PickOriginals()) { if (it.isNotEmpty()) node.add(it, album.id) }
        if (!selection.active && setup !is Setup.Removed && !album.leaving) AddButton(Modifier.align(Alignment.BottomEnd).navigationBarsPadding().padding(20.dp)) {
            picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageAndVideo))
        }
        SelectionBar(selection, album.photos, node, previews, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 16.dp))
        if (menu) AlbumMenu(album, node, { open(Screen.Export(album.id)) }, back) { menu = false }
        writing?.let { (day) ->
            Write(day?.let { date(it, "EEEE, d. MMMM") } ?: album.title, (if (day == null) album.text else album.days[day])?.text.orEmpty(), { writing = null }) { node.write(album.id, day, it) }
        }
    }

private data class Writing(val day: LocalDate?)

@Composable
private fun Pencil(onClick: () -> Unit) = IconButton(onClick, IconButtonDefaults.shapes()) {
    Icon(Icons.edit, stringResource(R.string.edit_text), Modifier.size(20.dp), MaterialTheme.colorScheme.primary)
}

/** Only the person who wrote the text sees this. */
@Composable
private fun Changed(text: Text?, onClick: () -> Unit) {
    if (text?.before == null) return
    val colours = MaterialTheme.colorScheme
    Row(
        Modifier.padding(end = 12.dp, top = 4.dp).fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(colours.primaryContainer).clickable(onClick = onClick).padding(16.dp, 14.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Text(stringResource(R.string.text_changed, text.by), Modifier.weight(1f), colours.onPrimaryContainer)
        Text(stringResource(R.string.look), color = colours.primary, style = MaterialTheme.typography.labelLargeEmphasized)
    }
}

@Composable
private fun Write(title: String, before: String, close: () -> Unit, onDone: (String) -> Unit) {
    var text by rememberSaveable { mutableStateOf(before) }
    val focus = remember { FocusRequester() }
    Sheet(title, close) {
        LaunchedEffect(Unit) { focus.requestFocus() }
        OutlinedTextField(
            text, { text = it.take(4000) }, Modifier.fillMaxWidth().focusRequester(focus), minLines = 4, shape = RoundedCornerShape(24.dp),
            textStyle = MaterialTheme.typography.bodyLarge, keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences),
        )
        BigButton(stringResource(R.string.done), Modifier.padding(top = 12.dp)) {
            if (text.trim() != before) onDone(text.trim())
            close()
        }
    }
}

@Composable
private fun AlbumMenu(album: Album, node: Node, onExport: () -> Unit, gone: () -> Unit, close: () -> Unit) {
    var asking by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf(album.title) }
    val count = if (album.mayDelete) 4 else 3
    when (asking) {
        "rename" -> Sheet(stringResource(R.string.rename), close) {
            val done = {
                if (name.isNotBlank()) {
                    node.rename(album.id, name.trim())
                    close()
                }
            }
            NameField(name, stringResource(R.string.album_name), focused = true, onDone = done) { name = it }
            BigButton(stringResource(R.string.done), Modifier.padding(top = 12.dp), enabled = name.isNotBlank(), onClick = done)
        }
        "drop" -> AskDrop(album, close) {
            node.drop(album.id)
            close()
            gone()
        }
        "delete" -> AskGiveUp(album, close) { own ->
            node.delete(album.id, own)
            close()
            gone()
        }
        else -> Sheet(album.title, close) {
            Choice(stringResource(R.string.export), stringResource(R.string.export_what), group(0, count), start = { Sign(Icons.upload) }) { close(); onExport() }
            Choice(stringResource(R.string.rename), null, group(1, count), start = { Sign(Icons.edit) }) { asking = "rename" }
            Choice(stringResource(R.string.drop), stringResource(R.string.drop_what, size(album.bytes)), group(2, count), start = { Sign(Icons.phone) }) { asking = "drop" }
            if (album.mayDelete) Choice(stringResource(R.string.delete_all), null, group(3, count), start = { Sign(Icons.delete) }) { asking = "delete" }
        }
    }
}

/** Only the album, or one's own pictures with it. As elsewhere, more than one takes the lock of the phone. */
@Composable
private fun AskGiveUp(album: Album, no: () -> Unit, yes: (Boolean) -> Unit) {
    val unlock = rememberUnlock()
    val title = stringResource(R.string.delete_album_ask, album.title)
    Ask(
        title, stringResource(R.string.give_up_why), stringResource(R.string.give_up), onNo = no,
        also = stringResource(R.string.give_up_own).takeIf { album.own > 0 }, onAlso = { if (album.own > 1) unlock(title, false) { yes(true) } else yes(true) },
    ) { yes(false) }
}

@Composable
fun AskDrop(album: Album, no: () -> Unit, yes: () -> Unit) =
    Ask(stringResource(R.string.drop_ask), stringResource(R.string.drop_why, size(album.bytes), album.title), stringResource(R.string.drop), danger = false, onNo = no, onYes = yes)

@Composable
fun BackButton(back: () -> Unit, modifier: Modifier) =
    FilledTonalIconButton(back, IconButtonDefaults.shapes(), modifier) { Icon(Icons.back, stringResource(R.string.back)) }
