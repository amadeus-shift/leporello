package ch.familyalbum

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BasicAlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch

@Composable
fun BigButton(text: String, modifier: Modifier = Modifier, quiet: Boolean = false, enabled: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    val size = modifier.fillMaxWidth().padding(vertical = 4.dp).heightIn(min = 64.dp)
    val label = @Composable { Text(text, style = MaterialTheme.typography.titleMediumEmphasized, textAlign = TextAlign.Center) }
    val scheme = MaterialTheme.colorScheme
    if (quiet) FilledTonalButton(onClick, ButtonDefaults.shapes(), size, enabled) { label() }
    else Button(onClick, ButtonDefaults.shapes(), size, enabled, if (danger) ButtonDefaults.buttonColors(scheme.error, scheme.onError) else ButtonDefaults.buttonColors()) { label() }
}

/** A page with a back arrow, a title and one thing to do. */
@Composable
fun Page(title: String, back: () -> Unit, content: @Composable ColumnScope.() -> Unit) =
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).safeDrawingPadding().imePadding(), Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 560.dp).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp, 72.dp, 16.dp, 24.dp)) {
            Text(title, Modifier.padding(8.dp, 0.dp, 8.dp, 20.dp).semantics { heading() }, style = MaterialTheme.typography.displaySmall)
            content()
        }
        BackButton(back, Modifier.align(Alignment.TopStart).padding(12.dp, 4.dp))
    }

@Composable
fun NameField(value: String, label: String, modifier: Modifier = Modifier, action: ImeAction = ImeAction.Done, focused: Boolean = false, onDone: () -> Unit = {}, onChange: (String) -> Unit) {
    val focus = remember { FocusRequester() }
    if (focused) LaunchedEffect(Unit) { focus.requestFocus() }
    OutlinedTextField(
        value, { onChange(it.take(40)) }, modifier.fillMaxWidth().focusRequester(focus), label = { Text(label) }, singleLine = true, shape = RoundedCornerShape(24.dp),
        textStyle = MaterialTheme.typography.titleLargeEmphasized, keyboardOptions = KeyboardOptions(KeyboardCapitalization.Words, imeAction = action),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
    )
}

/** Gives way while the finger goes back, like the pages do. For what floats above them. */
@Composable
fun Modifier.leaving(back: () -> Unit, enabled: Boolean = true): Modifier {
    val gone = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    PredictiveBackHandler(enabled) { progress ->
        try {
            progress.collect { gone.snapTo(it.progress) }
            back()
            scope.launch { gone.snapTo(0f) }
        } catch (e: CancellationException) {
            scope.launch { gone.animateTo(0f) }
            throw e
        }
    }
    return graphicsLayer {
        val size = 1f - .15f * gone.value
        scaleX = size
        scaleY = size
        alpha = 1f - .5f * gone.value
    }
}

/** Asks once more before something that cannot simply be undone. The text names what will happen. */
@Composable
fun Ask(title: String, why: String, yes: String, danger: Boolean = true, no: String = stringResource(R.string.cancel), onNo: () -> Unit, away: () -> Unit = onNo, also: String? = null, onAlso: () -> Unit = {}, onYes: () -> Unit) =
    BasicAlertDialog(away) {
        Column(Modifier.leaving(away).clip(RoundedCornerShape(36.dp)).background(MaterialTheme.colorScheme.surfaceContainerHigh).verticalScroll(rememberScrollState()).padding(24.dp)) {
            Text(title, style = MaterialTheme.typography.headlineSmallEmphasized)
            Text(why, Modifier.padding(top = 8.dp, bottom = 20.dp), MaterialTheme.colorScheme.onSurfaceVariant)
            BigButton(yes, danger = danger, onClick = onYes)
            also?.let { BigButton(it, danger = danger, onClick = onAlso) }
            BigButton(no, quiet = true, onClick = onNo)
        }
    }

/** From the bottom, with a title and a few things to choose from. */
@Composable
fun Sheet(title: String?, close: () -> Unit, content: @Composable ColumnScope.() -> Unit) = ModalBottomSheet(close, sheetState = rememberModalBottomSheetState(true)) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp, 0.dp, 16.dp, 24.dp), Arrangement.spacedBy(3.dp)) {
        title?.let { Text(it, Modifier.padding(8.dp, 0.dp, 8.dp, 14.dp).semantics { heading() }, style = MaterialTheme.typography.headlineMediumEmphasized) }
        content()
    }
}

/** Outer corners of a group are round, inner ones tight. */
fun group(index: Int, count: Int, round: Dp = 28.dp, tight: Dp = 6.dp): RoundedCornerShape {
    val top = if (index == 0) round else tight
    val end = if (index == count - 1) round else tight
    return RoundedCornerShape(top, top, end, end)
}

/** One line of a group: a sign or picture, what it is and what it does. */
@Composable
fun Choice(
    title: String, what: String?, shape: Shape, modifier: Modifier = Modifier, start: (@Composable () -> Unit)? = null, end: (@Composable () -> Unit)? = null, onClick: (() -> Unit)?,
) = Row(
    modifier.fillMaxWidth().clip(shape).background(MaterialTheme.colorScheme.surfaceContainerHighest)
        .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).heightIn(min = 76.dp).padding(16.dp, 12.dp),
    Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
) {
    start?.invoke()
    Column(Modifier.weight(1f)) {
        Text(title, style = MaterialTheme.typography.titleMediumEmphasized)
        what?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
    }
    end?.invoke()
}

@Composable
fun Sign(icon: ImageVector) = Box(Modifier.size(48.dp).background(MaterialTheme.colorScheme.primaryContainer, MaterialShapes.Cookie9Sided.toShape()), Alignment.Center) {
    Icon(icon, null, Modifier.size(24.dp), MaterialTheme.colorScheme.onPrimaryContainer)
}

@Composable
fun size(bytes: Long): String = android.text.format.Formatter.formatShortFileSize(LocalContext.current, bytes)

/** Above the content, about something that happened or needs a hand. Can be put away. */
@Composable
fun Card(title: String, text: String?, modifier: Modifier = Modifier, picture: (@Composable () -> Unit)? = null, close: (() -> Unit)? = null, onClick: (() -> Unit)? = null) = Row(
    modifier.fillMaxWidth().clip(RoundedCornerShape(32.dp)).background(MaterialTheme.colorScheme.primaryContainer)
        .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).heightIn(min = 72.dp).padding(12.dp),
    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
) {
    val on = MaterialTheme.colorScheme.onPrimaryContainer
    Box(Modifier.size(56.dp), Alignment.Center) { picture?.invoke() ?: Icon(Icons.family, null, tint = on) }
    Column(Modifier.weight(1f)) {
        Text(title, color = on, style = MaterialTheme.typography.titleMediumEmphasized)
        text?.let { Text(it, color = on, style = MaterialTheme.typography.bodyMedium) }
    }
    close?.let { androidx.compose.material3.IconButton(it, androidx.compose.material3.IconButtonDefaults.shapes()) { Icon(Icons.close, stringResource(R.string.dismiss), tint = on) } }
}
