package io.github.aiyuayaan.dwell

import org.json.JSONException
import org.json.JSONObject

/** What came back from a request. Status 0 is no network, and then `problem` says more. */
internal class Answer(val status: Int, val body: String = "", val retryAfter: String? = null, val etag: String = "", val problem: String? = null, val challenge: String? = null)

/** What is asked, and the field of the answer that must name it again. */
internal enum class Ask(val path: String, val names: String) {
    BATCH("/v1/batch", "batch"), CONSENT("/v1/consent", "install"), LINK("/v1/identify", "visitor"), FEEDBACK("/v1/feedback", "id"), CONTROLS("/v1/config", "")
}

internal sealed interface Do {
    class Delete(val receipt: JSONObject) : Do
    class Save(val values: JSONObject, val etag: String) : Do
    class Wait(val seconds: Long) : Do
    data object Keep : Do
    data object Drop : Do
    /** The token was too old. A newer one may be taken. */
    data object Fresh : Do
    data object NewVisitor : Do
    data object Split : Do
    data object BackOff : Do
}

internal const val DAY_SECONDS = 86_400L

/** Only an answer that names what was sent lets anything be deleted: a hotel answers every request with 200 and its login page. */
internal fun judge(ask: Ask, id: String, a: Answer): Do = when (a.status) {
    200 -> {
        val json = parse(a.body)
        if (ask == Ask.CONTROLS) json?.optJSONObject("values")?.let { Do.Save(it, a.etag) } ?: Do.BackOff
        else if (json?.opt(ask.names) == id) Do.Delete(json) else Do.BackOff
    }
    304 -> if (ask == Ask.CONTROLS) Do.Keep else Do.BackOff
    401 -> Do.Wait(DAY_SECONDS)
    403 -> when {
        ask != Ask.LINK -> Do.Wait(DAY_SECONDS)
        because(a, "expired") -> Do.Fresh
        else -> Do.Drop
    }
    409 -> if (ask == Ask.LINK) Do.NewVisitor else Do.BackOff
    413 -> if (ask == Ask.BATCH) Do.Split else Do.BackOff
    422 -> if (ask == Ask.LINK || ask == Ask.FEEDBACK || ask == Ask.CONSENT) Do.Drop else Do.BackOff
    429, 503 -> a.retryAfter?.trim()?.takeIf { it.isNotEmpty() && it.all { c -> c in '0'..'9' } }
        ?.let { Do.Wait((it.toLongOrNull() ?: DAY_SECONDS).coerceIn(1, DAY_SECONDS)) } ?: Do.BackOff
    else -> Do.BackOff
}

/** Whether the answer gives this reason. */
internal fun because(a: Answer, word: String): Boolean = parse(a.body)?.opt("error") == word

/** A list that is missing has nothing in it. */
internal fun JSONObject.lists(name: String, what: String): Boolean = optJSONArray(name)?.let { all -> (0 until all.length()).any { all.opt(it) == what } } == true

/** After failure number `failures`: between half and all of 10 s, doubled each time, up to an hour. `random` is 0 to 1. */
internal fun backOff(failures: Int, random: Double): Long {
    val full = minOf(10_000L shl (failures - 1).coerceIn(0, 10), 3_600_000L)
    return full / 2 + (random * (full / 2)).toLong()
}

/** In words for a debug screen. */
internal fun words(a: Answer): String = a.problem?.takeIf { a.status != 0 } ?: when (a.status) {
    0 -> "Dwell could not be reached. ${a.problem.orEmpty()}".trim()
    200 -> "The answer did not come from Dwell. Is there a login page in between?"
    401, 403 -> "Dwell refused the app key."
    429, 503 -> "Dwell is busy and asked to wait."
    else -> "Dwell answered with ${a.status}."
}

internal fun parse(text: String): JSONObject? = try {
    JSONObject(text)
} catch (_: JSONException) {
    null
} catch (_: StackOverflowError) {
    // Thousands of open brackets from a stranger.
    null
}
