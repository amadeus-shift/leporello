package ch.familyalbum

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.StatFs
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.delay

fun free(context: android.content.Context) = StatFs(context.filesDir.path).availableBytes

@Composable
fun SettingsPage(family: Family, albums: List<Album>, node: Node, open: (Screen) -> Unit, back: () -> Unit) = Page(stringResource(R.string.settings), back) {
    val context = LocalContext.current
    val prefs = remember { Prefs(context) }
    var mobile by remember { mutableStateOf(prefs.mobileData) }
    var background by remember { mutableStateOf(prefs.background) }
    var guarded by remember { mutableStateOf(prefs.guarded) }
    val activity = LocalActivity.current
    var renaming by rememberSaveable { mutableStateOf(false) }
    val used = albums.filter { it.away == null }.sumOf { it.bytes }
    val bin = albums.filter { it.deleted != null }
    val pictures = node.bin.collectAsStateWithLifecycle().value.sumOf { it.photos.size }
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        val updates = remember { Update.own(context) }
        var automatic by remember { mutableStateOf(Update.automatic(context)) }
        val count = 9 + (if (node.throughVolla) 0 else 1) + (if (bin.isEmpty() && pictures == 0) 0 else 1) + if (updates) 1 else 0
        var i = 0
        Choice(family.self.name, stringResource(R.string.name_face), group(i++, count), start = { Face(family.self.id, family.self.name, 48.dp) }) { renaming = true }
        Choice(stringResource(R.string.your_devices), pluralStringResource(R.plurals.devices, family.devices.size, family.devices.size), group(i++, count)) { open(Screen.Devices) }
        val unlock = rememberUnlock()
        val guard = stringResource(R.string.guard)
        // Both ways, or whoever picks up the phone could just switch it off.
        fun protect() = unlock(guard) {
            guarded = !guarded
            prefs.guarded = guarded
            Guard.open()
            activity?.let { Guard.cover(it, guarded) }
        }
        Choice(guard, stringResource(R.string.guard_what), group(i++, count), end = { Switch(guarded, null) }) { protect() }
        fun receive() {
            background = !background
            prefs.background = background
            Keeper.start(context, node)
            Sync.plan(context)
        }
        if (!node.throughVolla) Choice(stringResource(R.string.background), stringResource(R.string.background_what), group(i++, count), end = { Switch(background, null) }) { receive() }
        fun switch() {
            mobile = !mobile
            prefs.mobileData = mobile
            Sync.plan(context)
        }
        Choice(stringResource(R.string.mobile_data), stringResource(R.string.mobile_data_what), group(i++, count), end = { Switch(mobile, null) }) { switch() }
        Choice(stringResource(R.string.storage), stringResource(R.string.used_free, size(used), size(free(context))), group(i++, count)) { open(Screen.Storage) }
        if (bin.isNotEmpty() || pictures > 0) {
            val inside = listOfNotNull(
                if (bin.isEmpty()) null else pluralStringResource(R.plurals.albums, bin.size, bin.size),
                if (pictures == 0) null else pluralStringResource(R.plurals.pictures, pictures, pictures),
            )
            Choice(stringResource(R.string.bin), inside.joinToString(" · "), group(i++, count)) { open(Screen.Bin) }
        }
        Choice(stringResource(R.string.notices), stringResource(R.string.in_android), group(i++, count)) {
            context.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName))
        }
        fun update() {
            automatic = !automatic
            Update.automatic(context, automatic)
            if (automatic) Update.look(context, alone = { false })
        }
        if (updates) Choice(stringResource(R.string.auto_update), stringResource(R.string.auto_update_what), group(i++, count), end = { Switch(automatic, null) }) { update() }
        val version = remember { context.packageManager.getPackageInfo(context.packageName, 0).versionName }
        Choice(stringResource(R.string.support), stringResource(R.string.support_what), group(i++, count), end = { Icon(Icons.heart, null, tint = MaterialTheme.colorScheme.primary) }) { open(Screen.Support) }
        val website = "amadeus-shift.github.io/leporello/" + stringResource(R.string.website_page)
        Choice(stringResource(R.string.website), null, group(i++, count), start = { Icon(Icons.globe, null) }, end = { Icon(Icons.onward, null) }) { context.browse(website) }
        Choice(stringResource(R.string.about), stringResource(R.string.version, version!!), group(i, count)) { open(Screen.About) }
    }
    if (renaming) Myself(family, node) { renaming = false }
}

/** One's own name and picture in this family. */
@Composable
fun Myself(family: Family, node: Node, close: () -> Unit) {
    var name by rememberSaveable { mutableStateOf(family.self.name) }
    val done = {
        if (name.isNotBlank()) {
            node.rename(name.trim())
            close()
        }
    }
    Sheet(stringResource(R.string.name_face), close) {
        FacePicker(family.self.id, name, LocalFaces.current[family.self.id], node::setFace)
        NameField(name, stringResource(R.string.your_name), onDone = done) { name = it }
        BigButton(stringResource(R.string.done), Modifier.padding(top = 12.dp), enabled = name.isNotBlank(), onClick = done)
    }
}

@Composable
fun StoragePage(albums: List<Album>, node: Node, previews: Previews, back: () -> Unit) = Page(stringResource(R.string.storage), back) {
    val context = LocalContext.current
    val here = albums.filter { it.away == null }.sortedByDescending { it.bytes }
    val used = here.sumOf { it.bytes }
    val left = free(context)
    var dropping by remember { mutableStateOf<Album?>(null) }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(36.dp)).background(MaterialTheme.colorScheme.primaryContainer).padding(24.dp)) {
        val on = MaterialTheme.colorScheme.onPrimaryContainer
        Text(size(used), color = on, style = MaterialTheme.typography.displayMediumEmphasized)
        Text(stringResource(R.string.storage_used), color = on)
        LinearWavyProgressIndicator({ (used.toFloat() / (used + left)).coerceIn(0f, 1f) }, Modifier.padding(vertical = 16.dp).fillMaxWidth().height(12.dp))
        Text(stringResource(R.string.storage_free, size(left)), color = on)
    }
    Text(stringResource(R.string.by_album), Modifier.padding(8.dp, 24.dp, 8.dp, 12.dp), style = MaterialTheme.typography.titleLargeEmphasized)
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        val shown = here.filter { it.count > 0 }
        shown.forEachIndexed { i, album ->
            val own = album.year == null && album.deleted == null
            Choice(
                album.year?.let { stringResource(R.string.loose, it) } ?: album.title,
                if (album.leaving) stringResource(R.string.leaving) else if (album.deleted != null) stringResource(R.string.bin) else pluralStringResource(R.plurals.pictures, album.count, album.count),
                group(i, shown.size), start = { AlbumFace(album, previews) },
                end = { Text(size(album.bytes), style = MaterialTheme.typography.titleMediumEmphasized) },
                onClick = if (own && !album.leaving) ({ dropping = album }) else null,
            )
        }
    }
    Text(stringResource(R.string.storage_hint), Modifier.padding(8.dp, 16.dp), MaterialTheme.colorScheme.onSurfaceVariant)
    dropping?.let { AskDrop(it, { dropping = null }) { node.drop(it.id); dropping = null } }
}

@Composable
fun DevicesPage(family: Family, node: Node, onAdd: () -> Unit, back: () -> Unit) = Page(stringResource(R.string.your_devices), back) {
    var removing by remember { mutableStateOf<Device?>(null) }
    val unlock = rememberUnlock()
    val adding = stringResource(R.string.add_device)
    val signingOut = stringResource(R.string.sign_out_ask)
    val devices = family.devices.sortedByDescending { it.isThis }
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        devices.forEachIndexed { i, device ->
            Choice(
                stringResource(if (device.isThis) R.string.this_device else R.string.other_device),
                stringResource(R.string.since, day(device.since.atZone(ZoneId.systemDefault()).toLocalDate())), group(i, devices.size), start = { Sign(Icons.phone) },
                onClick = if (device.isThis) null else ({ removing = device }),
            )
        }
    }
    // Whoever is out cannot let anybody in.
    val setup by node.setup.collectAsStateWithLifecycle()
    if (setup !is Setup.Removed) BigButton(adding, Modifier.padding(top = 20.dp), onClick = onAdd)
    removing?.let { device ->
        Ask(signingOut, stringResource(R.string.sign_out_why), stringResource(R.string.sign_out), onNo = { removing = null }) {
            removing = null
            unlock(signingOut) { node.remove(device) }
        }
    }
}

@Composable
fun BinPage(albums: List<Album>, isAdmin: Boolean, node: Node, previews: Previews, close: () -> Unit) = Page(stringResource(R.string.bin), close) {
    val bin = albums.filter { it.deleted != null }
    val pictures by node.bin.collectAsStateWithLifecycle()
    var restoring by remember { mutableStateOf<Album?>(null) }
    var back by remember { mutableStateOf<Pair<String, List<Long>>?>(null) }
    val count = bin.size + pictures.size
    fun left(deleted: Instant) = (30 - Duration.between(deleted, Instant.now()).toDays()).coerceAtLeast(0).toInt()
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        pictures.forEachIndexed { i, (photos, deleted) ->
            val title = photos.singleOrNull()?.let { stringResource(R.string.photo_on, date(it.taken, "d. MMMM y")) } ?: pluralStringResource(R.plurals.pictures, photos.size, photos.size)
            val left = left(deleted)
            Choice(title, pluralStringResource(R.plurals.gone_in, left, left), group(i, count), start = { Box(Modifier.size(52.dp)) { Preview(photos[0].id, previews, null, RoundedCornerShape(14.dp)) } }) { back = title to photos.map { it.id } }
        }
        bin.forEachIndexed { i, album ->
            val left = left(album.deleted!!)
            Choice(album.title, pluralStringResource(R.plurals.gone_in, left, left), group(pictures.size + i, count), start = { AlbumFace(album, previews) }, onClick = if (isAdmin) ({ restoring = album }) else null)
        }
    }
    if (bin.isNotEmpty() || pictures.isEmpty()) Text(stringResource(if (bin.isEmpty()) R.string.bin_empty else if (isAdmin) R.string.bin_hint else R.string.bin_hint_member), Modifier.padding(8.dp, 16.dp), MaterialTheme.colorScheme.onSurfaceVariant)
    back?.let { (title, photos) ->
        Ask(stringResource(R.string.restore_ask, title), stringResource(R.string.restore_why), stringResource(R.string.restore), danger = false, onNo = { back = null }) {
            node.restore(photos)
            back = null
        }
    }
    restoring?.let { album ->
        Ask(stringResource(R.string.restore_ask, album.title), stringResource(R.string.restore_why), stringResource(R.string.restore), danger = false, onNo = { restoring = null }) {
            node.restore(album.id)
            restoring = null
        }
    }
}

private val libraries = listOf(
    "Holochain" to "CAL-1.0", "iroh" to "Apache-2.0 / MIT", "RustCrypto" to "Apache-2.0 / MIT", "UniFFI" to "MPL-2.0", "JNA" to "Apache-2.0 / LGPL-2.1",
    "Jetpack Compose, CameraX" to "Apache-2.0", "ZXing" to "Apache-2.0", "AndroidSVG" to "Apache-2.0", "XZ for Java" to "0BSD",
)

@Composable
fun AboutPage(back: () -> Unit) = Page(stringResource(R.string.app_name), back) {
    Text(stringResource(R.string.about_text), Modifier.padding(8.dp, 0.dp, 8.dp, 20.dp), style = MaterialTheme.typography.bodyLarge)
    Text(stringResource(R.string.built_with), Modifier.padding(8.dp, 0.dp, 8.dp, 12.dp), style = MaterialTheme.typography.titleLargeEmphasized)
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        libraries.forEachIndexed { i, (name, licence) -> Choice(name, licence, group(i, libraries.size), onClick = null) }
    }
}

private const val COFFEE = "buymeacoffee.com/alphamiro"
private const val LIGHTNING = "m.g@cake.cash"

/** False if nothing on this phone can open it. */
private fun Context.show(address: String) = runCatching { startActivity(Intent(Intent.ACTION_VIEW, address.toUri())) }.isSuccess

private fun Context.browse(page: String) { show("https://$page") }

/** Both open where one can pay: the page in the browser, the address in a Lightning wallet. Without one it is copied. */
@Composable
fun SupportPage(back: () -> Unit) = Page(stringResource(R.string.support), back) {
    val context = LocalContext.current
    var copied by remember { mutableStateOf(false) }
    if (copied) LaunchedEffect(Unit) {
        delay(2_000)
        copied = false
    }
    fun copy() {
        context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Lightning", LIGHTNING))
        copied = true
    }
    Text(stringResource(R.string.support_why), Modifier.padding(8.dp, 0.dp, 8.dp, 20.dp), style = MaterialTheme.typography.bodyLarge)
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Choice("Buy Me a Coffee", COFFEE, group(0, 2), start = { Sign(Icons.coffee) }) { context.browse(COFFEE) }
        Choice("Lightning", if (copied) stringResource(R.string.copied) else LIGHTNING, group(1, 2), start = { Sign(Icons.bolt) }, end = {
            IconButton(::copy) { Icon(if (copied) Icons.check else Icons.copy, stringResource(R.string.copy)) }
        }) { if (!context.show("lightning:$LIGHTNING")) copy() }
    }
}

/** What somebody else changed in a text of this person. */
@Composable
fun ChangesPage(album: Album, day: LocalDate?, node: Node, back: () -> Unit) = Page(stringResource(R.string.changes), back) {
    val now = if (day == null) album.text else album.days[day]
    // Kept, so the page does not go blank while it closes.
    val text = remember { now }
    val before = text?.before ?: return@Page
    Text("${day?.let { date(it, "EEEE, d. MMMM") } ?: album.title} · ${stringResource(R.string.by, text.by)}", Modifier.padding(8.dp, 0.dp, 8.dp, 14.dp), style = MaterialTheme.typography.titleLargeEmphasized)
    val scheme = MaterialTheme.colorScheme
    Text(
        buildAnnotatedString {
            changes(before, text.text).forEach { (word, change) ->
                when (change) {
                    0 -> append(word)
                    1 -> withStyle(SpanStyle(scheme.onPrimaryContainer, fontWeight = FontWeight.Bold, background = scheme.primaryContainer)) { append(word) }
                    else -> withStyle(SpanStyle(scheme.onSurfaceVariant, textDecoration = TextDecoration.LineThrough)) { append(word) }
                }
                append(' ')
            }
        },
        Modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(scheme.surfaceContainerHigh).padding(20.dp), style = MaterialTheme.typography.bodyLarge,
    )
    BigButton(stringResource(R.string.fine), Modifier.padding(top = 20.dp)) { node.textSeen(album.id, day); back() }
    BigButton(stringResource(R.string.my_text_back), quiet = true) { node.write(album.id, day, before); node.textSeen(album.id, day); back() }
}

/** Word by word: 0 stayed, 1 is new, -1 is gone. */
fun changes(before: String, after: String): List<Pair<String, Int>> {
    fun words(text: String) = text.split(' ', '\n').filter(String::isNotEmpty)
    val a = words(before)
    val b = words(after)
    val common = Array(a.size + 1) { IntArray(b.size + 1) }
    for (i in a.indices.reversed()) for (j in b.indices.reversed()) common[i][j] = if (a[i] == b[j]) common[i + 1][j + 1] + 1 else maxOf(common[i + 1][j], common[i][j + 1])
    return buildList {
        var i = 0
        var j = 0
        while (i < a.size || j < b.size) when {
            i < a.size && j < b.size && a[i] == b[j] -> { add(a[i++] to 0); j++ }
            i < a.size && (j == b.size || common[i + 1][j] >= common[i][j + 1]) -> add(a[i++] to -1)
            else -> add(b[j++] to 1)
        }
    }
}
