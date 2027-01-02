package ch.familyalbum

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.RectF
import com.caverock.androidsvg.SVG

const val DRAWING = "image/svg+xml"

/** Sharp enough to zoom into, and a third of the memory of the largest photo. */
private const val SIDE = 3072

/** Whether this is an SVG. Android has no reader for them, but the PC adds them like any other picture. */
internal fun isDrawing(bytes: ByteArray): Boolean {
    val start = String(bytes, 0, minOf(bytes.size, 65_536), Charsets.UTF_8).trimStart('\uFEFF', ' ', '\t', '\r', '\n')
    return start.startsWith("<") && Regex("<(\\w+:)?svg[\\s>]").containsMatchIn(start)
}

/** An SVG on white paper. Null if it cannot be read; it may come from anybody, so nothing in it may stop the app. */
internal fun drawing(bytes: ByteArray, side: Int = SIDE): Bitmap? = try {
    // Entities could blow up to any size. Files and addresses outside are never opened, as no resolver is registered.
    SVG.setInternalEntitiesEnabled(false)
    val svg = SVG.getFromInputStream(bytes.inputStream())
    val box = svg.documentViewBox
    val width = svg.documentWidth.takeIf { it > 0 } ?: box?.width() ?: 512f
    val height = svg.documentHeight.takeIf { it > 0 } ?: box?.height() ?: 512f
    if (box == null) svg.setDocumentViewBox(0f, 0f, width, height)
    val scale = side / maxOf(width, height)
    val picture = Bitmap.createBitmap((width * scale).toInt().coerceIn(1, side), (height * scale).toInt().coerceIn(1, side), Bitmap.Config.ARGB_8888)
    svg.setDocumentWidth("100%")
    svg.setDocumentHeight("100%")
    picture.eraseColor(Color.WHITE)
    svg.renderToCanvas(Canvas(picture), RectF(0f, 0f, picture.width.toFloat(), picture.height.toFloat()))
    picture
} catch (_: Exception) {
    null
} catch (_: StackOverflowError) {
    null
} catch (_: OutOfMemoryError) {
    null
}
