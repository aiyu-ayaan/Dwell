package io.github.aiyuayaan.dwell

import android.util.Base64
import androidx.work.ExistingWorkPolicy
import java.io.File
import java.util.concurrent.Executor

const val MINUTE = 60_000L
const val START = 1_766_300_000_000

/** A phone whose clocks and threads the test moves by hand. `close` is a killed process: a new [client] finds what it left. */
class Phone(val folder: File, val server: TinyServer = TinyServer()) {
    var wall = START
    var clock = 1_000_000L
    var run = "1"
    var random = 1.0
    var maxBytes = MOST_BYTES_KEPT
    /** How long something was to wait, in the order of the calls. */
    val waits = ArrayList<Long>()
    var version = "2.1.0"
    var language = "pt-BR"
    val works = ArrayList<Pair<ExistingWorkPolicy, Long>>()

    private class Timer(val due: Long, val work: () -> Unit)
    private val timers = ArrayList<Timer>()
    private val queue = ArrayDeque<Runnable>()
    private var running = false
    /** The process is killed before its thread does what it was given. */
    var dead = false
    /** The thread is busy, and does all of it when this is over. */
    var hold = false
        set(value) { field = value; if (!value) loop.execute { } }
    var controls = DwellControls()
        private set
    /** What the hardware of the phone gives. */
    var chain: (ByteArray) -> List<ByteArray> = { emptyList() }

    private val loop = object : Loop {
        override fun execute(work: Runnable) {
            if (dead) return
            queue += work
            if (running || hold) return
            running = true
            try { while (queue.isNotEmpty()) queue.removeFirst().run() } finally { running = false }
        }
        override fun later(ms: Long, work: () -> Unit): () -> Unit {
            waits += ms
            val timer = Timer(clock + ms, work).also { timers += it }
            return { timers -= timer }
        }
    }

    internal fun client(settings: ControlSettings = ControlSettings(), key: String = "app_1", url: String = server.url, login: DwellLogin? = null): Client = worker().also {
        controls.ask = it::refresh
        controls.begin(settings)
        it.begin(DwellConfig(url, key, settings, login))
    }

    /** A process that the system started only to send. */
    internal fun worker(): Client {
        timers.clear()
        controls = DwellControls()
        val direct = Executor { it.run() }
        return Client(Env({ folder }, { Moment(wall, clock) }, run, loop, direct, direct, { policy, ms -> works += policy to ms }, version, "16", { language }, { random }, maxBytes, { chain(it) }, "Google Pixel 9"), controls)
    }

    /** Lets time pass and does on the way what is due. */
    fun pass(ms: Long) {
        val end = clock + ms
        while (true) {
            val next = timers.filter { it.due <= end }.minByOrNull { it.due } ?: break
            timers -= next
            move((next.due - clock).coerceAtLeast(0))
            loop.execute { next.work() }
        }
        move(end - clock)
    }

    private fun move(ms: Long) { wall += ms; clock += ms }
}

/** {"p": {"p": … 1}} with so many levels. */
fun nested(levels: Int): Map<String, Any?> = (1 until levels).fold(mapOf("p" to 1)) { inside: Map<String, Any?>, _ -> mapOf("p" to inside) }

fun token(sub: String, extra: String = ""): String {
    fun part(text: String) = Base64.encodeToString(text.toByteArray(), Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP)
    return "${part("""{"alg":"HS256"}""")}.${part("""{"sub":"$sub","exp":4102444800}""")}.sign$extra"
}

/** Says yes while Dwell is well, so that the choice has left before the test begins. */
internal fun Client.agree(server: TinyServer) {
    val answer = server.answer
    server.answer = ::receipt
    setConsent(true)
    server.answer = answer
    server.requests.removeAll { it.path == "/v1/consent" }
}
