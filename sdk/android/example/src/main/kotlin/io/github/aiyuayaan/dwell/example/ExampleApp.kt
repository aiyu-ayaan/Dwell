package io.github.aiyuayaan.dwell.example

import android.app.Application
import android.content.Intent
import android.content.SharedPreferences
import androidx.core.content.edit
import io.github.aiyuayaan.dwell.ControlSettings
import io.github.aiyuayaan.dwell.Dwell
import io.github.aiyuayaan.dwell.DwellConfig
import io.github.aiyuayaan.dwell.DwellWho

/** Step 1: start. Nothing is recorded yet, that needs the person's agreement in [MainActivity]. */
class ExampleApp : Application() {
    lateinit var saved: SharedPreferences
        private set

    /** null: not asked yet. The app keeps the answer for its own screens, Dwell remembers it by itself. */
    var agreed: Boolean?
        get() = if (saved.contains("agreed")) saved.getBoolean("agreed", false) else null
        set(value) = saved.edit { putBoolean("agreed", value!!) }

    /** Who is signed in. A real app gets the token from its own backend. */
    var token: String
        get() = saved.getString("token", "")!!
        set(value) = saved.edit { putString("token", value) }

    /** What this app knows about itself, for lines of controls. */
    var plan = "free"

    val url get() = saved.getString("url", null) ?: BuildConfig.DWELL_URL
    val key get() = saved.getString("key", null) ?: BuildConfig.DWELL_KEY

    override fun onCreate() {
        super.onCreate()
        saved = getSharedPreferences("example", MODE_PRIVATE)
        start()
    }

    private fun start() {
        // A real app has its address and key in the code and needs no such check.
        if (key.isEmpty()) return
        Dwell.start(
            this,
            DwellConfig(
                url, key,
                ControlSettings(
                    // The file that the admin app exports.
                    defaults = ControlSettings.fromJson(resources.openRawResource(R.raw.controls).reader().readText()),
                    details = mapOf("plan" to plan),
                    // To see changes soon. Without `debug` it is at least a minute, and 15 minutes when nothing is said.
                    refreshSeconds = 10,
                    debug = true,
                ),
                // Dwell asks who is signed in, so this app calls neither `identify` nor `reset`.
                login = { _, answer -> answer(if (token.isEmpty()) DwellWho.Nobody else DwellWho.Token(token)) },
            ),
        )
    }

    /** `adb shell am start -n …/.MainActivity --es url http://10.0.2.2:18080 --es key app_…` */
    fun take(intent: Intent) {
        val url = intent.getStringExtra("url")
        val key = intent.getStringExtra("key")
        if (url == null && key == null) return
        saved.edit { if (url != null) putString("url", url); if (key != null) putString("key", key) }
        start()
    }
}
