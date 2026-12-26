package io.github.aiyuayaan.dwell

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyPairGenerator
import java.security.KeyStore

private const val ALIAS = "dwell_attest"
private const val MINUTE = 60_000L

/**
 * An app can ask that only its listed Android builds send. Then the phone's hardware signs which build this is,
 * and Dwell gives a pass for some hours. Used on the network threads only, so nothing of the app waits for it.
 * What is not taken meanwhile stays on the device.
 */
internal class Proof(private val chain: (ByteArray) -> List<ByteArray>, private val clock: () -> Long) {
    @Volatile private var pass = ""
    private var notBefore = 0L
    private var problem: String? = null

    /** `post` with the pass, and once more with a new one when Dwell asks for it. */
    fun send(base: String, path: String, key: String, body: String, etag: String, seconds: Int, later: (Long, () -> Unit) -> () -> Unit): Answer {
        fun once(used: String) = post(base + path, key, body, etag, seconds, later, if (used.isEmpty()) emptyMap() else mapOf("x-dwell-pass" to used))
        val used = pass
        val first = once(used)
        val challenge = first.challenge ?: return first
        synchronized(this) {
            // Another request may have got one meanwhile.
            if (pass == used && clock() >= notBefore) prove(base, key, challenge, seconds, later)
            // Dwell says to wait long. A build that was just allowed should not have to.
            if (pass == used) return Answer(first.status, retryAfter = ((notBefore - clock()) / 1000 + 1).coerceAtLeast(1).toString(), problem = problem)
        }
        return once(pass)
    }

    private fun prove(base: String, key: String, challenge: String, seconds: Int, later: (Long, () -> Unit) -> () -> Unit) {
        val certificates = try { chain(challenge.toByteArray()) } catch (_: Exception) { emptyList() }
        if (certificates.isEmpty()) return failed("This phone cannot prove which build it is.", 24 * 60)
        val body = JSONObject().put("challenge", challenge).put("chain", JSONArray(certificates.map { Base64.encodeToString(it, Base64.NO_WRAP) }))
        val answer = post("$base/v1/attest", key, body.toString(), "", seconds, later)
        val said = try { JSONObject(answer.body) } catch (_: Exception) { JSONObject() }
        when (answer.status) {
            200 -> { pass = said.optString("pass"); problem = null }
            409 -> failed("This build is not on the list in the Dwell admin app.", 10)
            422 -> failed("Dwell did not accept the proof of this phone: ${said.optString("error")}.", 60)
            else -> failed("Dwell did not look at the proof of this phone yet.", 1)
        }
    }

    private fun failed(why: String, minutes: Int) {
        problem = why
        notBefore = clock() + minutes * MINUTE
    }
}

/** A new key in the phone's hardware, and the certificates that describe it and the app that made it. The key is not needed afterwards. */
internal fun attestedChain(challenge: ByteArray): List<ByteArray> {
    val keys = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore")
    keys.initialize(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN).setDigests(KeyProperties.DIGEST_SHA256).setAttestationChallenge(challenge).build())
    keys.generateKeyPair()
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    return try { store.getCertificateChain(ALIAS).orEmpty().map { it.encoded } } finally { store.deleteEntry(ALIAS) }
}
