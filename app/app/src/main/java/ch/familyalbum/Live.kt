package ch.familyalbum

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.graphics.createBitmap
import androidx.core.graphics.drawable.IconCompat
import androidx.core.graphics.withRotation
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import java.time.Instant
import java.time.temporal.ChronoUnit

/** Pictures on their way between this phone and [with]. Whoever receives hears of a picture only once it is nearly here, so [left] may be 0. */
data class Exchange(val with: List<Person>, val left: Int, val coming: Boolean)

fun Family.exchange(): Exchange? {
    val with = members.filter { it.id != me && it.online && it.busy }
    val left = self.missing + with.sumOf { it.missing }
    return if (with.isEmpty()) null else Exchange(with, left, left == 0 || self.missing > 0)
}

/** Pictures are on their way here, or this phone is so new that they probably are. */
fun Family.expects(now: Instant): Boolean {
    val shared = members.size > 1 || devices.size > 1
    val new = devices.any { it.isThis && it.since > now.minus(1, ChronoUnit.DAYS) }
    return self.missing > 0 || exchange()?.coming == true || shared && new
}

/**
 * Shows an exchange as a live notification: a small picture travels from one face to the other. It also keeps the exchange
 * going when the person leaves the app.
 */
class Live(private val context: Context, private val node: Node, private val visible: () -> Boolean) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    init {
        // Quiet, it only accompanies.
        manager.createNotificationChannel(NotificationChannel(CHANNEL, context.getString(R.string.sync), NotificationManager.IMPORTANCE_LOW))
        CoroutineScope(SupervisorJob() + Dispatchers.Default).launch { while (true) accompany() }
    }

    private suspend fun accompany() {
        var now = node.family.first { it.exchange() != null }.exchange() ?: return
        var total = now.left
        var left = now.left
        var steps = 0
        var since = 0
        var quiet = 0
        node.hurry(true)
        try {
            while (quiet < 4) {
                val next = node.family.value.exchange()
                if (next == null) quiet++ else {
                    quiet = 0
                    // The last one has just gone; that does not turn the direction around.
                    if (next.left > 0 || total == 0) now = next
                    total = maxOf(total, next.left)
                    if (next.left != left) since = 0
                    left = next.left
                }
                show(build(now, total, left, steps++, since++))
                delay(1_000)
            }
        } finally {
            node.hurry(false)
            if (!Keeper.wanted(context, node)) context.stopService(Intent(context, Keeper::class.java))
            manager.cancel(ID)
        }
    }

    private fun show(notification: Notification) {
        when {
            Keeper.running || Sync.running -> manager.notify(ID, notification)
            // Android only allows it from an app that is open.
            visible() -> Keeper.launch(context)
        }
    }

    private fun build(now: Exchange, total: Int, left: Int, step: Int, since: Int): Notification {
        val done = total - left
        val me = node.family.value.self
        val (from, to) = if (now.coming) now.with.first() to me else me to now.with.first()
        val style = NotificationCompat.ProgressStyle()
            .setProgressSegments(listOf(NotificationCompat.ProgressStyle.Segment(maxOf(total, 1) * FINE).setColor(accent(1))))
            // Between two pictures it creeps on, so that one sees it live. Without a number it travels again and again.
            .setProgress(if (total == 0) step * 3 % FINE else minOf(done * FINE + minOf(since * 2, FINE - 2), total * FINE))
            .setProgressTrackerIcon(IconCompat.createWithBitmap(polaroid(ROCK[step % ROCK.size])))
            .setProgressStartIcon(IconCompat.createWithBitmap(face(from)))
            .setProgressEndIcon(IconCompat.createWithBitmap(face(to)))
        val open = PendingIntent.getActivity(context, ID, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        return NotificationCompat.Builder(context, CHANNEL).setSmallIcon(R.drawable.ic_notice)
            .setContentTitle(context.getString(R.string.syncs_with, now.with.joinToString(", ") { it.name }))
            .setContentText(if (total == 0) context.getString(R.string.arriving) else if (total == 1) null else context.getString(R.string.pictures_of, done, total))
            .setShortCriticalText("$done/$total".takeIf { total > 1 && it.length <= 7 })
            .setStyle(style).setContentIntent(open).setCategory(NotificationCompat.CATEGORY_PROGRESS).setColor(accent(1))
            .setVisibility(if (Prefs(context).guarded) NotificationCompat.VISIBILITY_SECRET else NotificationCompat.VISIBILITY_PRIVATE)
            .setOngoing(true).setOnlyAlertOnce(true).setRequestPromotedOngoing(true).setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE).build()
    }

    private fun accent(which: Int) = if (Build.VERSION.SDK_INT < 31) 0xFF3F5F90.toInt() else context.getColor(
        when (which) {
            1 -> android.R.color.system_accent1_600
            2 -> android.R.color.system_accent2_600
            else -> android.R.color.system_accent3_600
        },
    )

    private val faces = mutableMapOf<Pair<Long, String>, Bitmap>()

    private fun face(person: Person) = faces.getOrPut(person.id to person.name) {
        createBitmap(SIZE, SIZE).also {
            val canvas = Canvas(it)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent(listOf(2, 1, 3)[Math.floorMod(person.id, 3)]) }
            canvas.drawCircle(SIZE / 2f, SIZE / 2f, SIZE / 2f, paint)
            paint.apply { color = Color.WHITE; textSize = SIZE * .56f; textAlign = Paint.Align.CENTER; typeface = Typeface.DEFAULT_BOLD }
            canvas.drawText(person.name.take(1), SIZE / 2f, SIZE / 2f - (paint.ascent() + paint.descent()) / 2, paint)
        }
    }

    private val polaroids = mutableMapOf<Float, Bitmap>()

    private fun polaroid(tilt: Float) = polaroids.getOrPut(tilt) {
        createBitmap(SIZE, SIZE).also {
            Canvas(it).withRotation(tilt, SIZE / 2f, SIZE / 2f) {
                val paint = Paint(Paint.ANTI_ALIAS_FLAG)
                fun box(colour: Long, left: Float, top: Float, right: Float, bottom: Float, round: Float) =
                    drawRoundRect(RectF(left * SIZE, top * SIZE, right * SIZE, bottom * SIZE), round * SIZE, round * SIZE, paint.apply { color = colour.toInt() })
                box(0xFF3B4A63, .15f, .08f, .85f, .92f, .09f)
                box(0xFFFFFFFF, .18f, .11f, .82f, .89f, .07f)
                box(0xFF9CCBEB, .25f, .18f, .75f, .68f, .02f)
                drawCircle(.62f * SIZE, .31f * SIZE, .07f * SIZE, paint.apply { color = 0xFFFFE9A8.toInt() })
                drawPath(Path().apply { moveTo(.25f * SIZE, .58f * SIZE); lineTo(.42f * SIZE, .36f * SIZE); lineTo(.56f * SIZE, .52f * SIZE); lineTo(.64f * SIZE, .44f * SIZE); lineTo(.75f * SIZE, .58f * SIZE); close() }, paint.apply { color = 0xFF2F5640.toInt() })
                box(0xFF4285A8, .25f, .56f, .75f, .68f, 0f)
            }
        }
    }

    companion object {
        const val ID = 1
        private const val CHANNEL = "live"
        private const val SIZE = 96
        private const val FINE = 20
        private val ROCK = listOf(-12f, 0f, 12f, 0f)
    }
}

/**
 * As long as it runs Android lets Leporello go on behind other apps. Without Volla Cloud it always runs, as nobody else could
 * take in what the family sends. It holds no wake lock: the processor sleeps until something arrives.
 */
class Keeper : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val manager = getSystemService(NotificationManager::class.java)
        // Out of the way: no sign at the top of the screen. The person may also switch it off, all goes on without it.
        manager.createNotificationChannel(NotificationChannel(CHANNEL, getString(R.string.background), NotificationManager.IMPORTANCE_MIN).apply { setShowBadge(false) })
        val open = PendingIntent.getActivity(this, ID, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val notification = NotificationCompat.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_notice).setContentTitle(getString(R.string.background))
            .setContentIntent(open).setOngoing(true).setSilent(true).setShowWhen(false).setVisibility(NotificationCompat.VISIBILITY_SECRET).build()
        try {
            ServiceCompat.startForeground(this, ID, notification, if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0)
        } catch (e: IllegalStateException) {
            // Android brought it back at a moment when it does not allow this. The next look in the background tries again.
            Log.i("FamilyAlbum", "cannot stay: $e")
            stopSelf()
            return START_NOT_STICKY
        }
        running = true
        return START_STICKY
    }

    override fun onDestroy() {
        running = false
    }

    companion object {
        private const val ID = 2
        private const val CHANNEL = "background"

        @Volatile
        var running = false
            private set

        /** Only with a family, and not if Volla Cloud does it or the person does not want it. */
        fun wanted(context: Context, node: Node) = !node.throughVolla && Prefs(context).background && node.families.value.isNotEmpty()

        /** Begins with the first family and ends with the last. */
        fun follow(context: Context, node: Node) {
            CoroutineScope(SupervisorJob() + Dispatchers.Default).launch {
                node.families.map { it.isNotEmpty() }.distinctUntilChanged().collect { start(context, node) }
            }
        }

        fun start(context: Context, node: Node) {
            if (wanted(context, node)) { if (!running) launch(context) } else if (running) context.stopService(Intent(context, Keeper::class.java))
        }

        /** Android allows it while the app is open, and just after the phone was switched on or the app was updated. */
        fun launch(context: Context) = try {
            context.startForegroundService(Intent(context, Keeper::class.java))
            Unit
        } catch (e: IllegalStateException) {
            Log.i("FamilyAlbum", "cannot stay: $e")
            Unit
        }
    }
}

/** The phone was switched on, or the app was updated: back to work without being opened. */
class Started : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        // Starting the process was enough to read the families; that takes a moment.
        val wait = goAsync()
        val node = (context.applicationContext as AlbumApp).node
        CoroutineScope(Dispatchers.Default).launch {
            withTimeoutOrNull(8_000) { node.families.first { it.isNotEmpty() } }
            Keeper.start(context.applicationContext, node)
            wait.finish()
        }
    }
}
