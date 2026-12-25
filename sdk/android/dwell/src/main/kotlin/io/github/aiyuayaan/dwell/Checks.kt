package io.github.aiyuayaan.dwell

import android.util.Base64
import org.json.JSONArray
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
    val json = try {
        // org.json writes "\/" for "/", which the server does not count.
        if (fits(props, 20)) (JSONObject(props).toString() as String?)?.replace("\\/", "/") else null
    } catch (_: RuntimeException) {
        // Something that is not a value of JSON, or a map that another thread is changing.
        null
    }
    return json?.takeIf { it.toByteArray().size <= 8192 }
}

/**
 * Whether it is a value of JSON with at most so many levels. The server refuses a whole batch for one event that is nested deeper.
 * Anything else, such as an enum or a class of the app, org.json would turn into null or a text without a word.
 * It never goes deeper than `levels`, so a map that contains itself is no danger.
 */
internal fun fits(value: Any?, levels: Int): Boolean {
    val inside: Iterable<Any?> = when (value) {
        null, JSONObject.NULL, is String, is Char, is Boolean, is Number -> return true
        is Map<*, *> -> if (value.keys.all { it is String }) value.values else return false
        is Collection<*> -> value
        is Array<*> -> value.asIterable()
        is JSONObject -> value.keys().asSequence().map(value::opt).asIterable()
        is JSONArray -> (0 until value.length()).map(value::opt)
        // IntArray and the like.
        else -> return levels > 0 && value.javaClass.isArray
    }
    return levels > 0 && inside.all { fits(it, levels - 1) }
}

private val id = Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")

internal fun isId(text: String?): Boolean = text != null && id.matches(text)

internal fun valid(kind: FeedbackKind, score: Int?, message: String): Boolean =
    letters(message) <= 5000 && '\u0000' !in message && (score == null || score in 1..5) &&
        if (kind == FeedbackKind.RATING) score != null else message.isNotBlank()

/** The person in a sign-in token. The signature is for the server to check. */
internal fun person(token: String): String? = try {
    val middle = Base64.decode(token.split('.')[1], Base64.URL_SAFE or Base64.NO_PADDING)
    // Text only, as the server wants it.
    (JSONObject(String(middle)).opt("sub") as? String)?.takeIf { it.isNotBlank() }
} catch (_: JSONException) {
    null
} catch (_: RuntimeException) {
    null
}
