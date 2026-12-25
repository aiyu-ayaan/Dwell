package io.github.aiyuayaan.dwell

import org.json.JSONObject
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

class Request(val path: String, val headers: Map<String, String>, val body: String) {
    val json: JSONObject get() = JSONObject(body)
    val events: List<JSONObject> get() = json.optJSONArray("events").let { all -> (0 until (all?.length() ?: 0)).map { all!!.getJSONObject(it) } }
    val names: List<String> get() = events.map { it.getString("name") }
}

class Reply(val status: Int, val body: String = "", val headers: Map<String, String> = emptyMap())

/** As little of a web server as the library needs. `answer` gives null to cut the connection after the request was read. */
class TinyServer(@Volatile var answer: (Request) -> Reply? = ::receipt) : AutoCloseable {
    private val socket = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    private val open = AtomicInteger()
    val url = "http://127.0.0.1:${socket.localPort}"
    val requests = CopyOnWriteArrayList<Request>()
    /** The most requests, controls left out, that were open at one moment. */
    val together = AtomicInteger()

    init {
        thread(isDaemon = true) { while (!socket.isClosed) try { socket.accept().let { thread(isDaemon = true) { serve(it) } } } catch (_: java.io.IOException) { } }
    }

    fun batches() = requests.filter { it.path == "/v1/batch" }
    fun asked(path: String) = requests.filter { it.path == path }
    override fun close() = socket.close()

    private fun serve(from: Socket) = from.use {
        val input = from.getInputStream().buffered()
        val first = line(input).split(' ')
        if (first.size < 2) return@use
        val headers = generateSequence { line(input).ifEmpty { null } }.associate { it.substringBefore(':').lowercase() to it.substringAfter(':').trim() }
        val request = Request(first[1], headers, String(input.readNBytes(headers["content-length"]?.toInt() ?: 0)))
        val sends = request.path != "/v1/config"
        if (sends) together.accumulateAndGet(open.incrementAndGet(), ::maxOf)
        requests += request
        val reply = answer(request)
        if (sends) open.decrementAndGet()
        if (reply == null) return@use
        val body = reply.body.toByteArray()
        from.getOutputStream().write(("HTTP/1.1 ${reply.status} x\r\ncontent-length: ${body.size}\r\nconnection: close\r\n" +
            reply.headers.entries.joinToString("") { "${it.key}: ${it.value}\r\n" } + "\r\n").toByteArray() + body)
    }

    private fun line(from: InputStream): String = buildString { while (true) { val c = from.read(); if (c < 0 || c == '\n'.code) break; if (c != '\r'.code) append(c.toChar()) } }
}

/** What a healthy Dwell answers. */
fun receipt(r: Request): Reply = when (r.path) {
    "/v1/batch" -> Reply(200, """{"batch":"${r.json.getString("batch")}","accepted":${r.events.size},"refused":[]}""")
    "/v1/consent" -> Reply(200, """{"install":"${r.json.getString("install")}","refused_purposes":[]}""")
    "/v1/identify" -> Reply(200, """{"visitor":"${r.json.getString("visitor")}"}""")
    "/v1/feedback" -> Reply(200, """{"id":"${r.json.getString("id")}"}""")
    else -> Reply(200, """{"values":{}}""", mapOf("etag" to "\"none\""))
}
