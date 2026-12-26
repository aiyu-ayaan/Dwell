package io.github.aiyuayaan.dwell

import java.io.InputStream
import java.net.HttpURLConnection
import java.net.MalformedURLException
import java.net.Proxy
import java.net.URL

private const val LONGEST_ANSWER = 1_000_000
private val OWN_COMPUTER = setOf("localhost", "127.0.0.1", "10.0.2.2")

/** Null when nothing may be sent there. */
internal fun usable(address: String): String? = try {
    val url = URL(address.trim())
    address.trim().trimEnd('/').takeIf { url.host.isNotEmpty() && (url.protocol == "https" || url.protocol == "http" && url.host in OWN_COMPUTER) }
} catch (_: MalformedURLException) {
    null
}

/** `later` runs something after so many milliseconds and gives a way to cancel it. */
internal fun post(url: String, key: String, body: String, etag: String, seconds: Int, later: (Long, () -> Unit) -> () -> Unit, more: Map<String, String> = emptyMap()): Answer {
    var http: HttpURLConnection? = null
    var cancel = {}
    var done = false
    return try {
        val c = URL(url).let { if (it.host in OWN_COMPUTER) it.openConnection(Proxy.NO_PROXY) else it.openConnection() } as HttpURLConnection
        http = c
        // The two timeouts below count for each read, so a slow drip of bytes would go on for ever.
        cancel = later(seconds * 1000L) { c.disconnect() }
        c.connectTimeout = seconds * 1000
        c.readTimeout = seconds * 1000
        c.instanceFollowRedirects = false
        c.useCaches = false
        c.requestMethod = "POST"
        c.doOutput = true
        c.setRequestProperty("content-type", "application/json")
        c.setRequestProperty("x-app-key", key)
        more.forEach(c::setRequestProperty)
        if (etag.isNotEmpty()) c.setRequestProperty("if-none-match", etag)
        c.outputStream.use { it.write(body.toByteArray()) }
        val status = c.responseCode.coerceAtLeast(0)
        // These say why.
        val text = when (status) { 200 -> c.inputStream.use(::read); 403, 409, 422 -> c.errorStream?.use(::read).orEmpty(); else -> "" }
        done = status == 200
        Answer(status, text, c.getHeaderField("retry-after"), c.getHeaderField("etag").orEmpty(), challenge = c.getHeaderField("x-dwell-challenge"))
    } catch (e: Exception) {
        Answer(0, problem = e.message ?: e.javaClass.simpleName)
    } finally {
        cancel()
        // A connection that was read to its end serves the next batch too.
        if (!done) http?.disconnect()
    }
}

/** An answer that is too long is not from Dwell, so nothing of it is used. */
private fun read(from: InputStream): String {
    val all = java.io.ByteArrayOutputStream()
    val part = ByteArray(8192)
    while (true) {
        val n = from.read(part)
        if (n < 0) return all.toString("UTF-8")
        all.write(part, 0, n)
        if (all.size() > LONGEST_ANSWER) return ""
    }
}
