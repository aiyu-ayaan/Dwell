package io.github.aiyuayaan.dwell

import androidx.work.ExistingWorkPolicy
import java.io.File
import java.util.concurrent.Executor

/** One moment on both clocks: `wall` can be set by the user, `clock` only counts forward since the phone started. */
internal class Moment(val wall: Long, val clock: Long)

/** The one thread that owns the state. Tests drive it by hand. */
internal interface Loop : Executor {
    /** Gives a way to cancel it. */
    fun later(ms: Long, work: () -> Unit): () -> Unit
}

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
    val maxBytes: Long = 10L shl 20,
)

/** A wait before the next request. It is kept, so that a server which is down is not asked at each start of the process. */
internal class Pause(private val env: Env, private val store: Store, private val name: String) {
    private var until = 0L
    var byServer = false
        private set
    private var failures = 0

    init {
        val saved = store[name].split(' ')
        if (saved.size == 6) {
            val (run, clock, wall, length) = saved
            val now = env.now()
            until = if (run == env.run) clock.toLong() else now.clock + (wall.toLong() - now.wall).coerceIn(0, length.toLong())
            byServer = saved[4] == "server"
            failures = saved[5].toInt()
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
