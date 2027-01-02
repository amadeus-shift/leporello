package ch.familyalbum

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.BatteryManager
import android.os.Build
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/** Looks after the album now and then, should Android have ended [Keeper]. Android decides when and stops it after some minutes. */
class Sync : JobService() {
    private var work: Job? = null

    override fun onStartJob(parameters: JobParameters): Boolean {
        val app = application as AlbumApp
        running = true
        work = CoroutineScope(Dispatchers.Default).launch {
            Keeper.start(app, app.node)
            Update.look(app, alone = { app.visible == 0 })
            // On the charger there is time for many pictures. Otherwise only a short look, for comments and requests.
            delay(if (getSystemService(BatteryManager::class.java).isCharging) 9 * 60_000L else 150_000L)
            running = false
            jobFinished(parameters, false)
        }
        return true
    }

    override fun onStopJob(parameters: JobParameters): Boolean {
        running = false
        work?.cancel()
        return true
    }

    companion object {
        @Volatile
        var running = false
            private set

        /** Also after the phone was switched on. Again with other rules, if the person changes them. */
        fun plan(context: Context) {
            if (!Prefs(context).background) return context.getSystemService(JobScheduler::class.java).cancel(1)
            val job = JobInfo.Builder(1, ComponentName(context, Sync::class.java)).setPeriodic(15 * 60_000L).setPersisted(true)
                .setRequiredNetworkType(if (Prefs(context).mobileData) JobInfo.NETWORK_TYPE_ANY else JobInfo.NETWORK_TYPE_UNMETERED).build()
            val jobs = context.getSystemService(JobScheduler::class.java)
            // Planning it anew ends the one that is running, and that one may be why the app was started at all.
            if (jobs.getPendingJob(1) != job) jobs.schedule(job)
        }
    }
}

/** When somebody has to do something, like letting a person in, and when somebody wrote a comment. */
class Notices(private val context: Context, node: Node, private val visible: () -> Boolean) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    init {
        manager.createNotificationChannel(NotificationChannel(CHANNEL, context.getString(R.string.family), NotificationManager.IMPORTANCE_HIGH))
        manager.createNotificationChannel(NotificationChannel(COMMENTS, context.getString(R.string.comments), NotificationManager.IMPORTANCE_DEFAULT))
        CoroutineScope(SupervisorJob() + Dispatchers.Default).launch {
            // Which comments were announced already, also after a restart.
            val announced = context.getSharedPreferences("announced", Context.MODE_PRIVATE)
            var before = emptySet<Int>()
            node.families.collect { families ->
                val now = mutableMapOf<Int, Notice>()
                for (family in families) {
                    val which = if (families.size > 1) " · ${family.name}" else ""
                    for (request in family.requests) {
                        now[request.id.hashCode()] = Notice(
                            family.id, context.getString(if (request.own) R.string.own_in else R.string.wants_in, request.name) + which,
                            if (request.own) context.getString(R.string.own_in_why) else context.getString(R.string.notice_confirm, request.invitedBy),
                        )
                    }
                    val last = announced.getLong("${family.id}", 0)
                    for (comment in family.said) if (comment.arrived > last || comment.id.hashCode() in before) {
                        now[comment.id.hashCode()] = Notice(family.id, comment.by + which, comment.text, comment.photo)
                    }
                    family.said.maxOfOrNull { it.arrived }?.let { if (it > last) announced.edit { putLong("${family.id}", it) } }
                    family.takeover?.let { now[family.id.hashCode()] = Notice(family.id, context.getString(R.string.takeover) + which, context.getString(R.string.notice_takeover, it)) }
                }
                (before - now.keys).forEach(manager::cancel)
                if (!visible()) now.filterKeys { it !in before }.forEach { (id, text) -> show(id, text) }
                before = now.keys.toSet()
            }
        }
    }

    private class Notice(val family: Long, val title: String, val text: String, val photo: Long? = null)

    private fun show(id: Int, notice: Notice) {
        if (Build.VERSION.SDK_INT >= 33 && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        val open = PendingIntent.getActivity(context, id, Intent(context, MainActivity::class.java).putExtra(FAMILY, notice.family).apply { notice.photo?.let { putExtra(PHOTO, it) } }, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        manager.notify(id, Notification.Builder(context, if (notice.photo == null) CHANNEL else COMMENTS).setStyle(Notification.BigTextStyle().bigText(notice.text)).setSmallIcon(R.drawable.ic_notice).setContentTitle(notice.title).setContentText(notice.text).setContentIntent(open).setAutoCancel(true)
            .setVisibility(if (Prefs(context).guarded) Notification.VISIBILITY_SECRET else Notification.VISIBILITY_PRIVATE).build())
    }

    companion object {
        /** The notification opens the page of the family. */
        const val FAMILY = "family"

        /** And then the picture with its comments. */
        const val PHOTO = "photo"
        private const val CHANNEL = "family"
        private const val COMMENTS = "comments"
    }
}
