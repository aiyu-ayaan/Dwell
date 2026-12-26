package io.github.aiyuayaan.dwell

import android.annotation.SuppressLint
import android.app.Activity
import android.app.ActivityManager
import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import android.provider.Settings
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import java.util.Collections
import java.util.IdentityHashMap
import java.util.Locale
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/**
 * @property url where your Dwell takes in data, best a domain of your own. It must begin with `https://`
 * @property appKey the key of this app from the admin app. It is public
 * @property login how to find out who is signed in. With it, the app calls neither `identify` nor `reset`
 */
public class DwellConfig(
    public val url: String,
    public val appKey: String,
    public val controls: ControlSettings = ControlSettings(),
    public val login: DwellLogin? = null,
)

public enum class FeedbackKind { PROBLEM, IDEA, RATING, OTHER }

/** Events that were thrown away since this was last reported: the queue was full, Dwell refused them, or they had a wrong form. */
public data class DwellDropped(val full: Long = 0, val refused: Long = 0, val invalid: Long = 0)

/**
 * For a debug screen.
 *
 * @property waiting events on the device
 * @property lastSent when Dwell last took something, in milliseconds since 1970
 * @property problem the last problem in words, null when all is well
 * @property inMemory the storage of the device cannot be used, so waiting events are lost when the process ends
 * @property consent whether anything is recorded
 * @property refusedElsewhere the person said no on another device, so nothing is recorded here either. The app may ask again
 * @property needsToken the token of the login was too old, and a fresh one is asked for
 * @property messages choices about consent, sign-in links and feedback that wait on the device
 */
public data class DwellStatus(
    val waiting: Int = 0,
    val dropped: DwellDropped = DwellDropped(),
    val lastSent: Long? = null,
    val problem: String? = null,
    val inMemory: Boolean = false,
    val consent: Boolean = false,
    val refusedElsewhere: Boolean = false,
    val needsToken: Boolean = false,
    val messages: Int = 0,
)

/** Sends usage, feedback and sign-ins to your Dwell and reads its controls. Nothing here throws, waits for the network, or does anything before [start]. */
public object Dwell {
    /** Why [start] found nothing to start with. */
    @Volatile private var noFile: String? = null
    /** Exists from [start] on, or when the system starts the sending without the app. */
    @Volatile private var client: Client? = null
    @Volatile private var started = false
    /** In another process of the app than the main one, only this. */
    @Volatile private var elsewhere: Refusal? = null

    /** The controls. Before [start] every read gives its default. */
    @JvmStatic public val config: DwellControls = DwellControls()

    /** Call it once in `Application.onCreate`. A second call does nothing. */
    @JvmStatic public fun start(context: Context, config: DwellConfig) {
        synchronized(this) {
            if (started || elsewhere != null) return
            this.config.begin(config.controls)
            val app = context.applicationContext ?: context
            if (!isMainProcess(app)) {
                elsewhere = Refusal { folder(app) }
                thread(name = "dwell") { this.config.load(File(folder(app), "controls.json")) }
                return
            }
            val client = clientFor(app)
            this.config.ask = client::refresh
            client.begin(config)
            started = true
            (app as? Application)?.registerActivityLifecycleCallbacks(InUse(client, context as? Activity))
            watchNetwork(app, client)
        }
    }

    /**
     * The same with `assets/dwell-services.json`, the file that the admin app gives for your app.
     * Without a usable file nothing starts, and [status] says why.
     */
    @JvmStatic @JvmOverloads public fun start(context: Context, controls: ControlSettings = ControlSettings(), login: DwellLogin? = null) {
        val text = try { context.assets.open(FILE).bufferedReader().use { it.readText() } } catch (_: IOException) { null }
        val read = text?.let { fromFile(it, controls, login) }
        noFile = when {
            read != null -> return start(context, read)
            text == null -> "There is no assets/$FILE. Download it from the admin app."
            else -> "assets/$FILE cannot be read. Download it again from the admin app."
        }
    }

    /** Asks for nothing: the app asks the person and says the answer here. It is remembered and sent to Dwell: a no of somebody who is signed in counts on all their devices. Before the first `true` no event is kept. `false` deletes what waits, and counts from any process of the app. */
    @JvmStatic public fun setConsent(analytics: Boolean) {
        running()?.setConsent(analytics)
        if (!analytics) elsewhere?.set(true)
    }

    /** Something the person did. `props` takes text, numbers and booleans, never names, email addresses or passwords. */
    @JvmStatic @JvmOverloads public fun track(name: String, props: Map<String, Any?> = emptyMap()) { running()?.track(name, props) }

    /** After a sign-in, with the token that your backend signed. May be called at each start. Without consent it does nothing, so call it again after consent. */
    @JvmStatic public fun identify(token: String) { running()?.identify(token) }

    /** With `login` in the config: somebody signed in or out. Without this call a change is noticed within 5 minutes of use. */
    @JvmStatic public fun loginChanged() { running()?.loginChanged() }

    /** At sign-out, so that the next person on this device is somebody else. */
    @JvmStatic public fun reset() { running()?.reset() }

    /** Saves it for sending, also without consent. False when a text or a score is missing or wrong, or before [start]. */
    @JvmStatic @JvmOverloads public fun feedback(kind: FeedbackKind, score: Int? = null, message: String = ""): Boolean =
        running()?.feedback(kind, score, message) ?: false

    /** What the app knows about itself, for lines of controls. It is not stored. */
    @JvmStatic public fun setDetails(details: Map<String, Any?>) { running()?.setDetails(details) }

    @JvmStatic public fun status(): DwellStatus = running()?.status
        ?: DwellStatus(problem = if (elsewhere != null) "Dwell works only in the main process of the app. Here it only reads saved controls." else noFile ?: "Dwell.start was not called.")

    /** Sends now, unless Dwell asked to wait. */
    @JvmStatic public fun flush() { running()?.flush() }

    private fun running() = if (started) client else null

    /** The one client of this process, so that the app and [SendWorker] never send at the same time. Null outside the main process. */
    internal fun forWorker(context: Context): Client? = if (isMainProcess(context)) synchronized(this) { clientFor(context) } else null

    private fun clientFor(app: Context) = client ?: Client(env(app), config).also { client = it }

    private fun folder(app: Context) = File(app.noBackupFilesDir, "dwell")

    private fun env(app: Context): Env {
        val timer = Executors.newSingleThreadScheduledExecutor { Thread(it, "dwell").apply { isDaemon = true } }
        val handler = Handler(Looper.getMainLooper())
        val main = Executor { handler.post(it) }
        config.main = main
        // Read once, on the thread that sends first.
        val signed = lazy { signedBy(app) }
        return Env(
            folder = { folder(app) },
            now = { Moment(System.currentTimeMillis(), SystemClock.elapsedRealtime()) },
            // If a phone does not count its starts, each process is a run of its own.
            run = Settings.Global.getString(app.contentResolver, "boot_count") ?: uuid4(),
            loop = object : Loop {
                override fun execute(work: Runnable) = timer.execute(work)
                override fun later(ms: Long, work: () -> Unit): () -> Unit {
                    val waiting = timer.schedule(work, ms, TimeUnit.MILLISECONDS)
                    return { waiting.cancel(false) }
                }
            },
            net = Executors.newCachedThreadPool { Thread(it, "dwell-net").apply { isDaemon = true } },
            main = main,
            work = { policy, ms -> SendWorker.schedule(app, policy, ms) },
            version = try {
                app.packageManager.getPackageInfo(app.packageName, 0).versionName.orEmpty().take(50)
            } catch (_: PackageManager.NameNotFoundException) {
                ""
            },
            system = Build.VERSION.RELEASE.takeIf { it.all { c -> c.isDigit() || c == '.' } }.orEmpty(),
            language = { Locale.getDefault().toLanguageTag() },
            signed = { signed.value },
        )
    }

    private fun isMainProcess(app: Context): Boolean {
        val name = if (Build.VERSION.SDK_INT >= 28) Application.getProcessName()
        else (app.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).runningAppProcesses.orEmpty().find { it.pid == Process.myPid() }?.processName
        return name == null || name == app.applicationInfo.processName
    }

    private fun watchNetwork(app: Context, client: Client) = try {
        (app.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager).registerNetworkCallback(
            NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build(),
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = client.networkIsBack()
            },
        )
    } catch (_: RuntimeException) {
        // Some phones refuse this. Then the usual waiting times count.
    }
}

private const val FILE = "dwell-services.json"

/**
 * The package and the SHA-256 of the certificate it is signed with, so that the admin app can show builds it does not know.
 * Empty when the phone does not say. Anyone can make up these headers, so Dwell never refuses anything because of them.
 */
@Suppress("DEPRECATION") // The old way is the only one before Android 9.
@SuppressLint("PackageManagerGetSignatures")
internal fun signedBy(app: Context): Map<String, String> = try {
    val pm = app.packageManager
    val certificates = if (Build.VERSION.SDK_INT >= 28) pm.getPackageInfo(app.packageName, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo?.apkContentsSigners
    else pm.getPackageInfo(app.packageName, PackageManager.GET_SIGNATURES).signatures
    certificates?.firstOrNull()?.let { certificate ->
        val hash = MessageDigest.getInstance("SHA-256").digest(certificate.toByteArray()).joinToString("") { "%02x".format(Locale.ROOT, it) }
        mapOf("x-android-package" to app.packageName, "x-android-cert" to hash)
    }.orEmpty()
} catch (_: Exception) {
    emptyMap()
}

/** Null when it is not the file. */
internal fun fromFile(text: String, controls: ControlSettings, login: DwellLogin?): DwellConfig? = try {
    val file = JSONObject(text)
    DwellConfig(file.getString("url"), file.getString("appKey"), controls, login)
} catch (_: JSONException) {
    null
}

/** The app is in use while an activity is started. */
internal class InUse(private val client: Client, from: Activity?) : Application.ActivityLifecycleCallbacks {
    private val started = Collections.newSetFromMap(IdentityHashMap<Activity, Boolean>())
    private var front = false

    // Dwell.start was called late, by an activity that is already on the screen.
    init { if (from?.window?.peekDecorView()?.isShown == true) onActivityStarted(from) }

    override fun onActivityStarted(activity: Activity) {
        started += activity
        if (!front) client.toFront()
        front = true
    }

    // For a start that was called between the two.
    override fun onActivityResumed(activity: Activity) = onActivityStarted(activity)

    override fun onActivityStopped(activity: Activity) {
        started -= activity
        // Turning the phone stops the activity and starts it again.
        if (started.isNotEmpty() || activity.isChangingConfigurations || !front) return
        front = false
        client.toBack()
    }

    override fun onActivityCreated(activity: Activity, state: Bundle?) {}
    override fun onActivityPaused(activity: Activity) {}
    override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) {}
    override fun onActivityDestroyed(activity: Activity) {}
}
