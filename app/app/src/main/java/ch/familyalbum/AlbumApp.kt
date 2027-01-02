package ch.familyalbum

import android.app.Activity
import android.app.Application
import android.os.Bundle

class AlbumApp : Application() {
    val node: Node by lazy { createNode(this) }
    var visible = 0
        private set
    private lateinit var hold: Hold

    override fun onCreate() {
        super.onCreate()
        Notices(this, node) { visible > 0 }
        Live(this, node) { visible > 0 }
        Sync.plan(this)
        Keeper.follow(this, node)
        Hold(this, node) { visible > 0 }.also { hold = it }
        registerActivityLifecycleCallbacks(object : ActivityLifecycleCallbacks {
            override fun onActivityStarted(activity: Activity) {
                if (visible++ == 0) {
                    Keeper.start(this@AlbumApp, node)
                    node.open(true)
                    Update.look(this@AlbumApp, alone = { false })
                    Update.resume(this@AlbumApp)
                    hold.look()
                }
            }

            override fun onActivityStopped(activity: Activity) {
                if (--visible == 0) {
                    node.open(false)
                    hold.look()
                }
            }

            override fun onActivityCreated(activity: Activity, state: Bundle?) = Unit
            override fun onActivityResumed(activity: Activity) = Unit
            override fun onActivityPaused(activity: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) = Unit
            override fun onActivityDestroyed(activity: Activity) = Unit
        })
    }
}
