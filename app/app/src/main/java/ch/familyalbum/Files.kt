package ch.familyalbum

import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.media.ExifInterface
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.core.graphics.scale
import ch.familyalbum.core.NewPicture
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

private const val PREVIEW = 400
/** Larger than any screen; more would only cost memory. */
private const val SHOWN = 4096

private val exifTime = DateTimeFormatter.ofPattern("yyyy:MM:dd HH:mm:ss")
private val videoFormat = DateTimeFormatter.ofPattern("yyyyMMdd'T'HHmmss.SSSX")

/** The photo picker of Android, asked for whole originals: otherwise it takes out the place they were taken at. Before Android 17.1 it does so in any case. */
class PickOriginals : PickMultipleVisualMedia() {
    override fun createIntent(context: Context, input: PickVisualMediaRequest): Intent =
        super.createIntent(context, input).putExtra(MediaStore.EXTRA_REQUEST_LOCATION_METADATA_ACCESS, true)
}

/** What the album has to know about a file. The file itself is not touched. */
fun Context.describe(file: Uri): NewPicture {
    val type = contentResolver.getType(file) ?: "image/jpeg"
    return if (type.startsWith("video/")) describeVideo(file, type) else describePhoto(file, type)
}

/** Local time of the picture or video, as the camera wrote it. */
fun Context.taken(file: Uri): LocalDateTime {
    if (contentResolver.getType(file)?.startsWith("video/") != true) return photoTime(exif(file)) ?: modified(file)
    val retriever = MediaMetadataRetriever()
    return try {
        retriever.setDataSource(this, file)
        videoTime(retriever) ?: modified(file)
    } finally {
        retriever.release()
    }
}

fun Context.thumbnail(file: Uri): Bitmap? {
    if (contentResolver.getType(file)?.startsWith("video/") == true) {
        val retriever = MediaMetadataRetriever()
        return try {
            retriever.setDataSource(this, file)
            retriever.getFrameAtTime(0)
        } finally {
            retriever.release()
        }
    }
    if (contentResolver.getType(file) == DRAWING) return drawing(stream(file).use { it.readBytes() }, 400)
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    stream(file).use { BitmapFactory.decodeStream(it, null, bounds) }
    val options = BitmapFactory.Options().apply { inSampleSize = sample(minOf(bounds.outWidth, bounds.outHeight), 200) }
    val raw = stream(file).use { BitmapFactory.decodeStream(it, null, options) } ?: return null
    return Bitmap.createBitmap(raw, 0, 0, raw.width, raw.height, turn(exif(file)) ?: Matrix(), true)
}

private fun Context.exif(file: Uri) = runCatching { stream(file).use(::ExifInterface) }.getOrNull()

private fun photoTime(exif: ExifInterface?) = listOf(ExifInterface.TAG_DATETIME_ORIGINAL, ExifInterface.TAG_DATETIME_DIGITIZED, ExifInterface.TAG_DATETIME).firstNotNullOfOrNull { tag ->
        exif?.getAttribute(tag)?.let { runCatching { LocalDateTime.parse(it, exifTime) }.getOrNull() }
}

/** Many devices write 1904 if they do not know the time. */
private fun videoTime(retriever: MediaMetadataRetriever) = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DATE)
    ?.let { runCatching { Instant.from(videoFormat.parse(it)) }.getOrNull() }
    ?.let { LocalDateTime.ofInstant(it, ZoneId.systemDefault()) }?.takeIf { it.year > 1970 }

private fun Context.describePhoto(file: Uri, type: String): NewPicture {
    if (type == DRAWING) {
        val picture = drawing(stream(file).use { it.readBytes() }) ?: throw IOException("not a drawing this phone can read")
        return NewPicture(small(picture), modified(file).toEpochSecond(ZoneOffset.UTC), picture.width.toUInt(), picture.height.toUInt(), null, type)
    }
    val exif = exif(file)
    val taken = photoTime(exif)
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    stream(file).use { BitmapFactory.decodeStream(it, null, bounds) }
    val options = BitmapFactory.Options().apply { inSampleSize = sample(minOf(bounds.outWidth, bounds.outHeight), PREVIEW) }
    val raw = stream(file).use { BitmapFactory.decodeStream(it, null, options) } ?: throw IOException("not a picture this phone can read")
    val turned = turn(exif) ?: Matrix()
    val sideways = FloatArray(9).also(turned::getValues)[Matrix.MSCALE_X] == 0f
    val picture = Bitmap.createBitmap(raw, 0, 0, raw.width, raw.height, turned, true)
    val (width, height) = if (sideways) bounds.outHeight to bounds.outWidth else bounds.outWidth to bounds.outHeight
    return NewPicture(small(picture), (taken ?: modified(file)).toEpochSecond(ZoneOffset.UTC), width.toUInt(), height.toUInt(), null, type)
}

private fun Context.describeVideo(file: Uri, type: String): NewPicture {
    val retriever = MediaMetadataRetriever()
    try {
        retriever.setDataSource(this, file)
        fun number(key: Int) = retriever.extractMetadata(key)?.toLongOrNull() ?: 0
        val frame = retriever.getFrameAtTime(0) ?: throw IOException("not a video this phone can read")
        val taken = videoTime(retriever)
        val seconds = (number(MediaMetadataRetriever.METADATA_KEY_DURATION) + 500) / 1000
        return NewPicture(small(frame), (taken ?: modified(file)).toEpochSecond(ZoneOffset.UTC), frame.width.toUInt(), frame.height.toUInt(), seconds.coerceAtLeast(1).toUInt(), type)
    } finally {
        retriever.release()
    }
}

private fun Context.stream(file: Uri): InputStream = contentResolver.openInputStream(file) ?: throw IOException("cannot be opened")

/**
 * When the picture itself does not say when it was taken: the day in its name, then what the phone knows about the file.
 * Each column is asked for alone, because some places refuse the whole question over one they do not know.
 */
private fun Context.modified(file: Uri): LocalDateTime {
    fun <T> ask(column: String, read: Cursor.() -> T?): T? =
        runCatching { contentResolver.query(file, arrayOf(column), null, null, null)?.use { if (it.moveToFirst()) it.read() else null } }.getOrNull()
    fun time(column: String, unit: Long = 1) = ask(column) { getLong(0).takeIf { it > 0 }?.times(unit) }
    ask(OpenableColumns.DISPLAY_NAME) { getString(0) }?.let(::dayInName)?.let { return it.atTime(12, 0) }
    val time = time("datetaken") ?: time("last_modified") ?: time("date_modified", 1000)
    return LocalDateTime.ofInstant(time?.let(Instant::ofEpochMilli) ?: Instant.now(), ZoneId.systemDefault())
}

private val day = Regex("""(?<!\d)((?:19|20)\d\d)([-_.]?)(\d\d)\2(\d\d)(?!\d)""")

/** Messengers take the time out of a picture, but often leave the day in its name: IMG-20260804-WA0003.jpg. */
internal fun dayInName(name: String): LocalDate? = day.findAll(name).firstNotNullOfOrNull { found ->
    val (year, _, month, day) = found.destructured
    runCatching { LocalDate.of(year.toInt(), month.toInt(), day.toInt()) }.getOrNull()?.takeIf { it <= LocalDate.now() }
}

/** The middle of the picture as a small square-ish one of around 30 kB. */
private fun small(picture: Bitmap): ByteArray {
    val scale = PREVIEW / minOf(picture.width, picture.height).toFloat()
    // Panoramas would otherwise become large in one direction.
    val width = (picture.width * scale).toInt().coerceIn(1, PREVIEW * 2)
    val height = (picture.height * scale).toInt().coerceIn(1, PREVIEW * 2)
    val cut = Bitmap.createBitmap(
        picture, ((picture.width - width / scale) / 2).toInt().coerceAtLeast(0), ((picture.height - height / scale) / 2).toInt().coerceAtLeast(0),
        (width / scale).toInt().coerceIn(1, picture.width), (height / scale).toInt().coerceIn(1, picture.height),
    )
    val format = if (Build.VERSION.SDK_INT >= 30) Bitmap.CompressFormat.WEBP_LOSSY else @Suppress("DEPRECATION") Bitmap.CompressFormat.WEBP
    return ByteArrayOutputStream().also { cut.scale(width, height).compress(format, 80, it) }.toByteArray()
}

private fun sample(size: Int, wanted: Int): Int {
    var sample = 1
    while (size / (sample * 2) >= wanted) sample *= 2
    return sample
}

private fun turn(exif: ExifInterface?): Matrix? = when (exif?.getAttributeInt(ExifInterface.TAG_ORIENTATION, 1)) {
    2 -> Matrix().apply { setScale(-1f, 1f) }
    3 -> Matrix().apply { setRotate(180f) }
    4 -> Matrix().apply { setScale(1f, -1f) }
    5 -> Matrix().apply { setValues(floatArrayOf(0f, 1f, 0f, 1f, 0f, 0f, 0f, 0f, 1f)) }
    6 -> Matrix().apply { setValues(floatArrayOf(0f, -1f, 0f, 1f, 0f, 0f, 0f, 0f, 1f)) }
    7 -> Matrix().apply { setValues(floatArrayOf(0f, -1f, 0f, -1f, 0f, 0f, 0f, 0f, 1f)) }
    8 -> Matrix().apply { setValues(floatArrayOf(0f, 1f, 0f, -1f, 0f, 0f, 0f, 0f, 1f)) }
    else -> null
}

/** For the viewer: the original itself, turned the right way up. Null if the phone cannot read it. */
fun decode(bytes: ByteArray): Bitmap? = try {
    if (isDrawing(bytes)) drawing(bytes)
    else if (Build.VERSION.SDK_INT >= 28) {
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
            // Many pictures lack their last bytes, often unnoticed for years. What is there counts.
            decoder.setOnPartialImageListener { true }
            val longest = maxOf(info.size.width, info.size.height)
            if (longest > SHOWN) decoder.setTargetSize((info.size.width.toLong() * SHOWN / longest).toInt().coerceAtLeast(1), (info.size.height.toLong() * SHOWN / longest).toInt().coerceAtLeast(1))
        }
    } else {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        val options = BitmapFactory.Options().apply { inSampleSize = sample(maxOf(bounds.outWidth, bounds.outHeight), SHOWN) }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)?.let {
            val matrix = turn(runCatching { ExifInterface(ByteArrayInputStream(bytes)) }.getOrNull())
            if (matrix == null) it else Bitmap.createBitmap(it, 0, 0, it.width, it.height, matrix, true)
        }
    }
} catch (_: IOException) {
    null
}
