package io.github.aiyuayaan.dwell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** An app that wants to know which build sends. */
@RunWith(RobolectricTestRunner::class)
class ProofTest {
    @get:Rule val folder = TemporaryFolder()
    private val server = TinyServer()
    private val phone by lazy { Phone(folder.root, server) }
    private var listed = true

    private fun dwell(r: Request): Reply = when {
        r.path == "/v1/attest" -> if (listed) Reply(200, """{"pass":"p1","expires_in":100}""") else Reply(409, """{"error":"not_listed"}""")
        r.headers["x-dwell-pass"] == "p1" -> receipt(r)
        else -> Reply(503, "", mapOf("retry-after" to "3600", "x-dwell-challenge" to "asked"))
    }

    private fun agreed() = phone.client().also { it.agree(server); server.answer = ::dwell; server.requests.clear() }

    @Test fun it_proves_itself_when_asked_and_sends_again() {
        phone.chain = { asked -> listOf(asked, byteArrayOf(2)) }
        val client = agreed()
        client.track("x", emptyMap())
        client.flush()
        assertEquals(0, client.status.waiting)
        val proof = server.asked("/v1/attest").single().json
        assertEquals("asked", proof.getString("challenge"))
        assertEquals("YXNrZWQ=", proof.getJSONArray("chain").getString(0))
    }

    @Test fun a_build_that_is_not_listed_keeps_everything_until_it_is() {
        listed = false
        phone.chain = { listOf(it) }
        val client = agreed()
        client.track("x", emptyMap())
        client.flush()
        assertEquals(2, client.status.waiting)
        assertTrue(client.status.problem.orEmpty(), client.status.problem.orEmpty().contains("not on the list"))
        listed = true
        phone.pass(20 * MINUTE)
        client.networkIsBack()
        assertEquals(0, client.status.waiting)
    }

    @Test fun a_phone_that_cannot_prove_it_keeps_everything() {
        phone.chain = { error("no such hardware") }
        val client = agreed()
        client.track("x", emptyMap())
        client.flush()
        assertEquals(2, client.status.waiting)
        assertTrue(server.asked("/v1/attest").isEmpty())
        assertTrue(client.status.problem.orEmpty(), client.status.problem.orEmpty().contains("cannot prove"))
    }
}
