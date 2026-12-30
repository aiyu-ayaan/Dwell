package io.github.aiyuayaan.dwell

import android.os.StrictMode
import androidx.work.ExistingWorkPolicy
import java.io.File
import java.io.IOException
import java.util.concurrent.Executor

/** One moment on both clocks: `wall` can be set by the user, `clock` only counts forward since the phone started. */
internal class Moment(val wall: Long, val clock: Long)

/** The one thread that owns the state. Tests drive it by hand. */
internal interface Loop : Executor {
    /** Gives a way to cancel it. */
    fun later(ms: Long, work: () -> Unit): () -> Unit
}

/** If more wait, the oldest events go. */
internal const val MOST_BYTES_KEPT = 10L shl 20

/** What the library needs from the phone. Tests give their own. */
internal class Env(
    val folder: () -> File,
    val now: () -> Moment,
    /** Which start of the phone this is. */
    val run: String,
    val loop: Loop,
    /** Where requests run. */
    val net: Executor,
    /** Where the app is told about new values. */
    val main: Executor,
    /** Lets the system start the sending after so many milliseconds, also when the process is gone. */
    val work: (ExistingWorkPolicy, Long) -> Unit,
    val version: String,
    val system: String,
    val language: () -> String,
    val random: () -> Double = Math::random,
    val maxBytes: Long = MOST_BYTES_KEPT,
    /** The certificates of a new hardware key that was made with this challenge. */
    chain: (ByteArray) -> List<ByteArray> = { emptyList() },
    /** The phone's model. Only feedback says it. */
    val device: String = "",
) {
    val proof = Proof(chain) { now().clock }
}

/**
 * "No" is a file of its own, written before `setConsent` returns, so that it survives a kill in the next moment and counts from any process of the app.
 * While it is there, nothing is kept or sent, whatever the database says. This small file is the only disk access on the caller's thread.
 *
 * A "yes" does not delete it but gives it another name, because perhaps nobody has acted on the "no" yet: what waited before it must go first.
 */
internal class Refusal(private val folder: () -> File) {
    private val file by lazy { File(folder(), "refused") }

    private val trace by lazy { File(folder(), "refused.before") }

    val said get() = file.exists()
    /** There was a "no" and then a "yes". */
    val before get() = trace.exists()

    /** What waited before that "no" is gone. */
    fun forget() { trace.delete() }

    fun set(refused: Boolean) {
        val before = StrictMode.allowThreadDiskWrites()
        try {
            if (refused) { file.parentFile?.mkdirs(); file.createNewFile() } else file.renameTo(trace)
        } catch (_: IOException) {
            // A full disk. Then the database is the only one that knows.
        } finally {
            StrictMode.setThreadPolicy(before)
        }
    }
}

/** A wait before the next request. It is kept, so that a server which is down is not asked at each start of the process. */
internal class Pause(private val env: Env, private val store: Store, private val name: String) {
    private var until = 0L
    var byServer = false
        private set
    private var failures = 0

    init {
        val saved = store[name].split(' ')
        val times = saved.subList(1, saved.size).mapNotNull { it.toLongOrNull() }
        // A damaged one is no wait at all.
        if (saved.size == 6 && times.size == 4) {
            val (clock, wall, length, failed) = times
            val now = env.now()
            byServer = saved[4] == "server"
            failures = failed.toInt()
            until = now.clock + (if (saved[0] == env.run) clock - now.clock else wall - now.wall).coerceIn(0, length.coerceIn(0, DAY_SECONDS * 1500))
        }
    }

    fun left(): Long = (until - env.now().clock).coerceAtLeast(0)

    /** Not before `seconds`, and at most half as long again, so that not all devices come back at once. */
    fun asked(seconds: Long) = start((seconds * 1000 * (1 + env.random() / 2)).toLong(), true)

    fun failed() {
        failures++
        start(backOff(failures, env.random()), false)
    }

    fun over() {
        failures = 0
        until = 0
        store.change { store[name] = "" }
    }

    /** The network is back or somebody opened the app. A wait that the server asked for stays. */
    fun endEarly() { if (!byServer) until = 0 }

    private fun start(ms: Long, server: Boolean) {
        val now = env.now()
        until = now.clock + ms
        byServer = server
        store.change { store[name] = "${env.run} $until ${now.wall + ms} $ms ${if (server) "server" else "failure"} $failures" }
    }
}
