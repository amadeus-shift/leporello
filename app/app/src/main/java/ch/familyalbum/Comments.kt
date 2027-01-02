package ch.familyalbum

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val EMOJIS = listOf("❤️", "😂", "😮", "😢", "👍", "🎉")

/** What the line at the bottom is for, if not for a new comment. */
private sealed interface Purpose {
    val comment: Comment

    data class Answer(override val comment: Comment) : Purpose
    data class Edit(override val comment: Comment) : Purpose
}

@Composable
fun Comments(photo: Photo, family: Family, node: Node, close: () -> Unit) = ModalBottomSheet(close, sheetState = rememberModalBottomSheetState(true)) {
    var comments by remember(photo.id) { mutableStateOf(emptyList<Comment>()) }
    var reactions by remember(photo.id) { mutableStateOf(emptyList<Reaction>()) }
    var text by rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue()) }
    var writing by remember { mutableStateOf<Purpose?>(null) }
    var chosen by remember { mutableStateOf<Long?>(null) }
    var deleting by remember { mutableStateOf<Comment?>(null) }
    val scope = rememberCoroutineScope()
    val list = rememberLazyListState()
    val haptic = LocalHapticFeedback.current
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    suspend fun look() {
        comments = node.comments(photo.id)
        reactions = node.reactions(photo.id)
    }
    fun act(what: suspend () -> Unit) {
        scope.launch {
            runCatching { what() }
            look()
        }
    }
    // Others write, change and react while one is reading.
    LaunchedEffect(photo.id) {
        while (true) {
            look()
            delay(1_500)
        }
    }
    LaunchedEffect(comments.size) { if (comments.isNotEmpty()) list.animateScrollToItem(comments.lastIndex) }
    fun write(next: Purpose) {
        // Words begun for something else are not lost by answering.
        if (next is Purpose.Edit) text = TextFieldValue(next.comment.text, TextRange(next.comment.text.length)) else if (writing is Purpose.Edit) text = TextFieldValue()
        writing = next
        chosen = null
        focus.requestFocus()
        keyboard?.show()
    }
    fun react(comment: Comment?, emoji: String, mine: Boolean) {
        haptic.performHapticFeedback(HapticFeedbackType.Confirm)
        chosen = null
        act { node.react(photo.id, comment?.id, emoji.takeIf { !mine }) }
    }

    Box {
    Column(Modifier.imePadding().padding(16.dp, 0.dp, 16.dp, 16.dp)) {
        Text(stringResource(R.string.comments), Modifier.padding(8.dp, 0.dp, 8.dp, 8.dp).semantics { heading() }, style = MaterialTheme.typography.headlineMediumEmphasized)
        Emojis(reactions, Modifier.padding(bottom = 8.dp)) { emoji, mine -> react(null, emoji, mine) }
        LazyColumn(Modifier.weight(1f, fill = false).heightIn(max = 420.dp), list) {
            if (comments.isEmpty()) item { Text(stringResource(R.string.no_comments), Modifier.padding(8.dp, 12.dp), MaterialTheme.colorScheme.onSurfaceVariant) }
            items(comments, { it.id }) { comment ->
                val open = chosen == comment.id
                fun choose() {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    chosen = comment.id.takeIf { !open }
                }
                Column(
                    Modifier.animateItem().fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(if (open) MaterialTheme.colorScheme.surfaceContainerHighest else Color.Transparent)
                        .combinedClickable(onLongClick = ::choose, onClick = ::choose).padding(8.dp, 10.dp),
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        Face(comment.byId, comment.by, 44.dp)
                        Column(Modifier.weight(1f)) {
                            val about = listOfNotNull(comment.by, day(comment.time.atZone(ZoneId.systemDefault()).toLocalDate()), stringResource(R.string.edited).takeIf { comment.edited })
                            Text(about.joinToString(" · "), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                            comments.find { it.id == comment.answers }?.let { Quote(it.by, it.text, Modifier.padding(vertical = 4.dp)) }
                            Text(comment.text, style = MaterialTheme.typography.bodyLarge)
                            if (comment.reactions.isNotEmpty() && !open) FlowRow(Modifier.padding(top = 6.dp), Arrangement.spacedBy(6.dp), Arrangement.spacedBy(6.dp)) {
                                comment.reactions.forEach { Emoji(it.emoji, it, Modifier) { react(comment, it.emoji, it.mine) } }
                            }
                        }
                    }
                    AnimatedVisibility(open) {
                        Column {
                            Emojis(comment.reactions, Modifier.padding(top = 10.dp)) { emoji, mine -> react(comment, emoji, mine) }
                            FlowRow(Modifier.padding(top = 4.dp), Arrangement.spacedBy(8.dp)) {
                                Deed(Icons.answer, R.string.reply) { write(Purpose.Answer(comment)) }
                                if (comment.mayEdit) Deed(Icons.edit, R.string.edit_comment) { write(Purpose.Edit(comment)) }
                                if (comment.mayDelete) Deed(Icons.delete, R.string.delete) { deleting = comment; chosen = null }
                            }
                        }
                    }
                }
            }
        }
        writing?.let { now ->
            Row(Modifier.padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Quote(stringResource(if (now is Purpose.Edit) R.string.edit_comment else R.string.reply_to, now.comment.by), now.comment.text, Modifier.weight(1f))
                IconButton({ if (now is Purpose.Edit) text = TextFieldValue(); writing = null }, IconButtonDefaults.shapes()) { Icon(Icons.close, stringResource(R.string.cancel)) }
            }
        }
        Row(Modifier.padding(top = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            OutlinedTextField(
                text, { if (it.text.length <= 2000) text = it }, Modifier.weight(1f).focusRequester(focus), placeholder = { Text(stringResource(R.string.write_comment)) }, maxLines = 5,
                shape = RoundedCornerShape(28.dp), keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences),
            )
            FilledIconButton(
                {
                    val said = text.text.trim()
                    val how = writing
                    text = TextFieldValue()
                    writing = null
                    act {
                        try {
                            if (how is Purpose.Edit) node.editComment(photo.id, how.comment.id, said) else node.comment(photo.id, said, how?.comment?.id)
                        } catch (e: Exception) {
                            text = TextFieldValue(said, TextRange(said.length))
                            writing = how
                        }
                    }
                },
                IconButtonDefaults.shapes(), Modifier.size(56.dp), enabled = text.text.isNotBlank(),
            ) { Icon(Icons.send, stringResource(R.string.send)) }
        }
    }
    Cheers(photo, family, node, Modifier.matchParentSize())
    }
    deleting?.let { comment ->
        Ask(stringResource(R.string.delete_comment), comment.text, stringResource(R.string.delete), onNo = { deleting = null }) {
            deleting = null
            act { node.deleteComment(photo.id, comment.id) }
        }
    }
}

/** What an answer refers to. */
@Composable
private fun Quote(by: String, text: String, modifier: Modifier) = Row(modifier.height(IntrinsicSize.Min)) {
    Box(Modifier.width(4.dp).fillMaxHeight().background(MaterialTheme.colorScheme.primary, CircleShape))
    Column(Modifier.padding(start = 10.dp)) {
        Text(by, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelMediumEmphasized)
        Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium)
    }
}

/** All there are to choose from, with those the others chose. */
@Composable
private fun Emojis(reactions: List<Reaction>, modifier: Modifier, onReact: (String, Boolean) -> Unit) = Row(modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
    EMOJIS.forEach { emoji ->
        val reaction = reactions.find { it.emoji == emoji }
        Emoji(emoji, reaction, Modifier.weight(1f).height(44.dp)) { onReact(emoji, reaction?.mine == true) }
    }
}

@Composable
private fun Emoji(emoji: String, reaction: Reaction?, modifier: Modifier, onClick: () -> Unit) {
    val mine = reaction?.mine == true
    val colours = MaterialTheme.colorScheme
    val words = stringResource(R.string.react, emoji) + reaction?.let { ": " + it.by.joinToString(", ") }.orEmpty()
    val size by animateFloatAsState(if (mine) 1.15f else 1f, MaterialTheme.motionScheme.fastSpatialSpec())
    Row(
        modifier.clip(CircleShape).background(if (mine) colours.primaryContainer else colours.surfaceContainerHigh).clickable(onClick = onClick).padding(8.dp, 4.dp).clearAndSetSemantics { contentDescription = words; selected = mine },
        Arrangement.Center, Alignment.CenterVertically,
    ) {
        Text(emoji, Modifier.scale(size), style = MaterialTheme.typography.titleMedium)
        if (reaction != null) Text("${reaction.by.size}", Modifier.padding(start = 4.dp), if (mine) colours.onPrimaryContainer else colours.onSurfaceVariant, style = MaterialTheme.typography.labelMediumEmphasized)
    }
}

@Composable
private fun Deed(icon: ImageVector, what: Int, onClick: () -> Unit) = TextButton(onClick, ButtonDefaults.shapes(), contentPadding = PaddingValues(12.dp, 8.dp)) {
    Icon(icon, null, Modifier.size(18.dp))
    Text(stringResource(what), Modifier.padding(start = 6.dp))
}

@Composable
fun day(day: LocalDate): String {
    val today = LocalDate.now()
    return when (day) {
        today -> stringResource(R.string.today)
        today.minusDays(1) -> stringResource(R.string.yesterday)
        else -> date(day, if (day.year == today.year) "d. MMMM" else "d. MMMM y")
    }
}
