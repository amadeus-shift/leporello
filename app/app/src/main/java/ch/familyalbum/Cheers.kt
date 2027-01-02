package ch.familyalbum

import android.content.Context
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.offset
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.edit
import kotlin.math.PI
import kotlin.math.sin
import kotlinx.coroutines.delay

/** Milliseconds. */
private const val FLIGHT = 2_400

/** Somebody else's reaction to the picture, or to a comment on it. */
internal data class Cheer(val on: Long?, val emoji: String, val by: String) {
    val key get() = "$on $emoji $by"
}

/** What the others chose. Names are all there is, so one's own is taken out where one took part. */
internal fun cheers(reactions: List<Reaction>, comments: List<Comment>, me: String): List<Cheer> {
    fun of(on: Long?, all: List<Reaction>) = all.flatMap { r -> (if (r.mine) r.by - me else r.by).map { Cheer(on, r.emoji, it) } }
    return of(null, reactions) + comments.flatMap { of(it.id, it.reactions) }
}

/** Each reaction of somebody else flies by once: at once while the picture is open, otherwise the next time it is. */
@Composable
fun Cheers(photo: Photo, family: Family, node: Node, modifier: Modifier) {
    val played = LocalContext.current.getSharedPreferences("cheered", Context.MODE_PRIVATE)
    val haptic = LocalHapticFeedback.current
    val latest by rememberUpdatedState(family)
    var now by remember(photo.id) { mutableStateOf<Cheer?>(null) }
    LaunchedEffect(photo.id) {
        // The picture comes first.
        delay(600)
        while (true) {
            val all = cheers(node.reactions(photo.id), node.comments(photo.id), latest.self.name)
            val before = played.getStringSet("${photo.id}", null).orEmpty()
            val keys = all.map { it.key }.toSet()
            // What was taken back may come again.
            if (keys != before) played.edit { if (keys.isEmpty()) remove("${photo.id}") else putStringSet("${photo.id}", keys) }
            for (cheer in all.filter { it.key !in before }.takeLast(3)) {
                now = cheer
                haptic.performHapticFeedback(HapticFeedbackType.Confirm)
                delay(FLIGHT.toLong())
                now = null
                delay(100)
            }
            delay(2_000)
        }
    }
    now?.let { key(it) { Flight(it, latest.members.find { p -> p.name == it.by }, modifier) } }
}

/** A large emoji with the face of whoever sent it floats up through the picture, a few small ones along with it. */
@Composable
private fun Flight(cheer: Cheer, person: Person?, modifier: Modifier) {
    val time = remember { Animatable(0f) }
    LaunchedEffect(Unit) { time.animateTo(1f, tween(FLIGHT, easing = LinearEasing)) }
    // Quick at first, slow in the middle where one looks at it, and off.
    fun height(t: Float) = (.5f - t).let { it * it * it * 4 + it * .5f } * 1.4f
    fun seen(t: Float) = minOf(t / .12f, (1 - t) / .2f, 1f).coerceAtLeast(0f)
    BoxWithConstraints(modifier.clearAndSetSemantics { contentDescription = "${cheer.by} ${cheer.emoji}"; liveRegion = LiveRegionMode.Polite }, Alignment.Center) {
        val high = maxHeight
        repeat(6) { i ->
            val side = if (i % 2 == 0) -1 else 1
            Text(
                cheer.emoji,
                Modifier.graphicsLayer {
                    val t = ((time.value - .04f * i) / .76f).coerceIn(0f, 1f)
                    translationX = (side * (70 + i * 31 % 50) + 14 * sin(t * 2 * PI.toFloat() + i)).dp.toPx()
                    translationY = (high * height(t)).toPx() + (i * 23 % 60 - 30).dp.toPx()
                    rotationZ = side * 24 * (t - .5f)
                    alpha = seen(t) * .9f
                },
                fontSize = (24 + i * 7 % 15).sp,
            )
        }
        Box(
            Modifier.graphicsLayer {
                val t = time.value
                translationX = (80 * (t - .5f)).dp.toPx()
                translationY = (high * height(t)).toPx()
                rotationZ = 28 * (t - .5f) + 4 * sin(t * 4 * PI.toFloat())
                scaleX = .5f + .5f * (t / .4f).coerceAtMost(1f)
                scaleY = scaleX
                alpha = seen(t)
            },
        ) {
            Text(cheer.emoji, fontSize = 112.sp)
            Face(person?.id ?: cheer.by.hashCode().toLong(), cheer.by, 68.dp, Modifier.align(Alignment.BottomEnd).offset(16.dp, 4.dp))
        }
    }
}
