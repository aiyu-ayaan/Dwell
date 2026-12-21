package io.github.aiyuayaan.dwell

import android.util.Base64
import org.json.JSONException
import org.json.JSONObject
import java.security.SecureRandom
import java.util.UUID

private val random = SecureRandom()

/** Version 7: begins with the time, so rows of one time lie together in the database. */
internal fun uuid7(ms: Long): String =
    UUID((ms shl 16) or 0x7000L or random.nextInt(0x1000).toLong(), (random.nextLong() ushr 2) or Long.MIN_VALUE).toString()

internal fun uuid4(): String = UUID.randomUUID().toString()

internal fun letters(text: String): Int = text.codePointCount(0, text.length)

/** The properties as JSON, or null when the server would refuse the event. */
internal fun checked(name: String, props: Map<String, Any?>): String? {
    if (name.isBlank() || letters(name) > 100) return null
    // org.json writes "\/" for "/", which the server does not count.
    val json = try { JSONObject(props).toString() as String? } catch (_: RuntimeException) { null }?.replace("\\/", "/")
    return json?.takeIf { it.toByteArray().size <= 8192 }
}

internal fun valid(kind: FeedbackKind, score: Int?, message: String): Boolean =
    letters(message) <= 5000 && '\u0000' !in message && (score == null || score in 1..5) &&
        if (kind == FeedbackKind.RATING) score != null else message.isNotBlank()

/** The person in a sign-in token. The signature is for the server to check. */
internal fun person(token: String): String? = try {
    val middle = Base64.decode(token.split('.')[1], Base64.URL_SAFE or Base64.NO_PADDING)
    JSONObject(String(middle)).getString("sub").takeIf { it.isNotEmpty() }
} catch (_: JSONException) {
    null
} catch (_: RuntimeException) {
    null
}
