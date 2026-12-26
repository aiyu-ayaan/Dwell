package io.github.aiyuayaan.dwell

import android.util.AtomicFile
import kotlinx.coroutines.suspendCancellableCoroutine
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.util.concurrent.CopyOnWriteArraySet
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume

/** When new values start to count. */
public enum class Apply {
    /** At the next start of the app, or when it calls [DwellControls.apply]. */
    NEXT_START,

    /** As soon as they arrive. */
    AT_ONCE,
}

/** Where a value comes from. */
public enum class Source { SERVER, DEFAULT, NONE }

/** What [DwellControls.refresh] found. `WAITING`: it was asked too often, or Dwell asked to wait. */
public enum class Refresh { CHANGED, SAME, WAITING, FAILED }

/**
 * How the app gets its controls. Numbers outside their limits are moved to the nearest limit.
 *
 * @property defaults the values built into the app, used when a read has no default of its own. See [fromJson]
 * @property refreshSeconds how often to ask while the app is in use, at least 60, or 10 with [debug]
 * @property timeoutSeconds for one request, 1 to 30
 * @property apply when new values start to count
 * @property details what the app knows about itself, for example `mapOf("plan" to "pro")`. Text, numbers and booleans, up to 100
 * @property debug allows a short [refreshSeconds]
 */
public class ControlSettings(
    public val defaults: Map<String, Any?> = emptyMap(),
    public val refreshSeconds: Int = 900,
    public val timeoutSeconds: Int = 10,
    public val apply: Apply = Apply.NEXT_START,
    public val details: Map<String, Any?> = emptyMap(),
    public val debug: Boolean = false,
) {
    public companion object {
        /** The defaults from the file that the admin app exports. Empty when the text is not such a file. */
        public fun fromJson(text: String): Map<String, Any?> = parse(text).orEmpty().toMap()
    }
}

/** For a debug screen. `lastAnswer` is in milliseconds since 1970 and counts from the start of the process. */
public data class ControlsInfo(val lastAnswer: Long? = null, val problem: String? = null, val newValuesWait: Boolean = false)

/** The controls of the admin app. Reading never waits for the network: it gives the saved value, else the default. */
public class DwellControls internal constructor() {
    @Volatile private var settings: ControlSettings? = null
    private val loaded = CountDownLatch(1)

    /** The values that count, and the last ones that arrived. The same object when nothing waits for [apply]. */
    @Volatile private var now = JSONObject()
    @Volatile internal var newest = now
        private set
    internal var etag = ""
        private set
    private var file: AtomicFile? = null
    private val listeners = CopyOnWriteArraySet<(Set<String>) -> Unit>()
    internal var main: Executor = Executor { it.run() }
    @Volatile internal var info = ControlsInfo()
    internal var ask: ((Refresh) -> Unit) -> Unit = { it(Refresh.FAILED) }

    /** Without a [default] here or in [ControlSettings.defaults] it is false. */
    public fun bool(key: String, default: Boolean? = null): Boolean = read(key, default, false) { it as? Boolean }

    /** Without a [default] here or in [ControlSettings.defaults] it is empty. */
    public fun text(key: String, default: String? = null): String = read(key, default, "") { it as? String }

    /** Without a [default] here or in [ControlSettings.defaults] it is 0. */
    public fun double(key: String, default: Double? = null): Double = read(key, default, 0.0) { (it as? Number)?.toDouble() }

    /** A whole number. A number with a part gives the default. Without a default it is 0. */
    public fun long(key: String, default: Long? = null): Long = read(key, default, 0L) { (it as? Number)?.let(::whole) }

    /** A copy of a [JSONObject] or [JSONArray], or the text, number or boolean itself. */
    public fun json(key: String, default: Any? = null): Any? = read(key, default, null, ::copy)

    /** Every value that counts now: from Dwell, else from [ControlSettings.defaults]. */
    public fun all(): Map<String, Any?> = settings?.defaults.orEmpty() + current().toMap().filterValues { it != null }.mapValues { copy(it.value) }

    public fun source(key: String): Source = when {
        !current().isNull(key) -> Source.SERVER
        settings?.defaults?.get(key) != null -> Source.DEFAULT
        else -> Source.NONE
    }

    /** Asks now, at most once in 10 seconds. It never throws. */
    public suspend fun refresh(): Refresh = suspendCancellableCoroutine { waiting -> ask { waiting.resume(it) } }

    /** New values count from now on. Gives whether a value changed. */
    public fun apply(): Boolean {
        val changed = synchronized(this) {
            current()
            if (newest === now) return false
            val before = all()
            now = newest
            info = info.copy(newValuesWait = false)
            val after = all()
            (before.keys + after.keys).filterTo(HashSet()) { !same(before[it], after[it]) || it in before != it in after }
        }
        if (changed.isNotEmpty()) main.execute { listeners.forEach { it(changed) } }
        return changed.isNotEmpty()
    }

    /** Told on the main thread which keys changed, when new values start to count. Close the result to stop. */
    public fun onChange(listener: (changed: Set<String>) -> Unit): AutoCloseable {
        // Its own object, so that the same function can listen twice.
        val own: (Set<String>) -> Unit = { listener(it) }
        listeners += own
        return AutoCloseable { listeners -= own }
    }

    public fun info(): ControlsInfo = info

    /** From now on a read waits for the saved values. */
    internal fun begin(settings: ControlSettings) { this.settings = settings }

    internal fun load(from: File) {
        try {
            val file = AtomicFile(from).also { this.file = it }
            val saved = if (from.exists()) parse(String(file.readFully())) else null
            val values = saved?.optJSONObject("values") ?: return
            now = values
            newest = values
            etag = saved.optString("etag")
        } catch (_: IOException) {
            // Then the defaults count until the first answer.
        } finally {
            loaded.countDown()
        }
    }

    /** Gives whether the values differ from the last ones. */
    internal fun save(answer: JSONObject, etag: String): Boolean {
        // A value nested deeper could not be written and would take the others with it.
        val values = JSONObject()
        for (key in answer.keys()) answer.opt(key).let { if (fits(it, 100)) values.put(key, it) }
        val changed = !same(newest, values)
        synchronized(this) {
            this.etag = etag
            if (changed) newest = values
            info = info.copy(newValuesWait = newest !== now)
        }
        file?.let { file ->
            try {
                val text = JSONObject().put("values", values).put("etag", etag).toString().toByteArray()
                val out = file.startWrite()
                try {
                    out.write(text)
                    file.finishWrite(out)
                } catch (_: IOException) {
                    file.failWrite(out)
                }
            } catch (_: IOException) {
                // The values count in this process and are asked for again at the next start.
            }
        }
        if (settings?.apply == Apply.AT_ONCE) apply()
        return changed
    }

    private fun current(): JSONObject {
        // One small file is being read. Without this short wait the first screen would show defaults and then change.
        if (settings != null && loaded.count > 0) try { loaded.await(1, TimeUnit.SECONDS) } catch (_: InterruptedException) { Thread.currentThread().interrupt() }
        return now
    }

    private inline fun <T> read(key: String, default: T?, none: T, fits: (Any?) -> T?): T =
        fits(current().opt(key).orNull()) ?: default ?: fits(settings?.defaults?.get(key)) ?: none
}

/** Asks for controls when it is time to. Used only on the loop, where `act` brings the answer and looks at what is due next. */
internal class Asker(private val env: Env, private val store: Store, private val controls: DwellControls, config: DwellConfig, private val act: (() -> Unit) -> Unit) {
    val pause = Pause(env, store, "controls_pause")
    var front = false
    private val every = config.controls.refreshSeconds.coerceAtLeast(if (config.controls.debug) 10 else 60) * 1000L
    private val seconds = config.controls.timeoutSeconds.coerceIn(1, 30)
    private var details = simple(config.controls.details)
    private var language = ""
    private var askedAt: Long? = null
    private var wanted = true
    private var asking = false
    private val waiting = ArrayList<(Refresh) -> Unit>()

    fun setDetails(new: Map<String, Any>) {
        if (same(JSONObject(new), JSONObject(details))) return
        details = new
        wanted = true
    }

    fun refresh(done: (Refresh) -> Unit) {
        if (!asking) {
            if (store["url"].isEmpty()) return done(Refresh.FAILED)
            if (pause.byServer && pause.left() > 0 || askedAt.let { it != null && env.now().clock - it < 10_000 }) return done(Refresh.WAITING)
            pause.endEarly()
            wanted = true
        }
        waiting += done
    }

    /** Asks if it is due. Gives the milliseconds until it is due again. */
    fun turn(): Long? {
        if (store["url"].isEmpty()) return null
        val since = askedAt?.let { env.now().clock - it } ?: 0
        if (front && askedAt != null && (since >= every || env.language() != language)) wanted = true
        if (wanted && !asking && pause.left() == 0L) ask()
        return if (asking) null else if (wanted) pause.left() else if (front) every - since else null
    }

    private fun ask() {
        wanted = false
        asking = true
        askedAt = env.now().clock
        language = env.language()
        val body = JSONObject().put("install", store["install"]).put("platform", "android").put("version", env.version).put("language", language)
            .put("system", "android").put("system_version", env.system).put("details", JSONObject(details)).toString()
        val url = store["url"] + Ask.CONTROLS.path
        val key = store["key"]
        val etag = controls.etag
        env.net.execute {
            val answer = post(url, key, body, etag, seconds, env.loop::later, env.signed())
            act { answered(answer) }
        }
    }

    private fun answered(answer: Answer) {
        asking = false
        var found = Refresh.FAILED
        try {
            found = understood(answer)
        } finally {
            waiting.forEach { it(found) }
            waiting.clear()
        }
    }

    private fun understood(answer: Answer): Refresh {
        val verdict = judge(Ask.CONTROLS, "", answer)
        val found = when (verdict) {
            is Do.Save -> if (controls.save(verdict.values, verdict.etag)) Refresh.CHANGED else Refresh.SAME
            Do.Keep -> Refresh.SAME
            else -> Refresh.FAILED
        }
        if (found == Refresh.FAILED) {
            controls.info = controls.info.copy(problem = words(answer))
            wanted = true
            if (verdict is Do.Wait) pause.asked(verdict.seconds) else pause.failed()
        } else {
            controls.info = controls.info.copy(lastAnswer = env.now().wall, problem = null)
            pause.over()
        }
        return found
    }
}

/** Only what the server takes, so that one wrong detail does not cost all controls. */
internal fun simple(details: Map<String, Any?>): Map<String, Any> = buildMap {
    for ((key, value) in details) if (size < 100 && (value is String || value is Boolean || value is Number && value.toDouble().isFinite())) put(key, value)
}

private fun whole(number: Number): Long? {
    if (number is Long || number is Int) return number.toLong()
    val value = number.toDouble()
    return if (value % 1.0 == 0.0 && value >= -9.2e18 && value <= 9.2e18) value.toLong() else null
}

private fun Any?.orNull(): Any? = if (this == JSONObject.NULL) null else this

private fun copy(value: Any?): Any? = when (value) {
    is JSONObject -> JSONObject(value.toString())
    is JSONArray -> JSONArray(value.toString())
    else -> value
}

private fun JSONObject?.orEmpty(): JSONObject = this ?: JSONObject()

private fun JSONObject.toMap(): Map<String, Any?> = keys().asSequence().associateWith { opt(it).orNull() }

/** 20 and 20.0 are the same value, and the order of a group does not matter. */
private fun same(a: Any?, b: Any?): Boolean = when {
    a is Number && b is Number -> a == b || a.toDouble() == b.toDouble()
    a is JSONObject && b is JSONObject -> a.length() == b.length() && a.keys().asSequence().all { b.has(it) && same(a.opt(it), b.opt(it)) }
    a is JSONArray && b is JSONArray -> a.length() == b.length() && (0 until a.length()).all { same(a.opt(it), b.opt(it)) }
    else -> a == b
}
