package io.github.aiyuayaan.dwell

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

/** Every group of contract/cases.json, sent through the whole library to a server in this test. */
@RunWith(RobolectricTestRunner::class)
class ContractTest {
    @get:Rule val folder = TemporaryFolder()
    private val cases = JSONObject(File(System.getProperty("dwell.cases")!!).readText())

    private fun each(group: String, check: (JSONObject, String) -> Unit) = objects(cases.getJSONArray(group)).forEach { check(it, "$group: ${it.optString("case")}") }
    private fun objects(all: JSONArray) = (0 until all.length()).map(all::getJSONObject)
    private fun JSONObject.repeated(name: String) = optJSONArray("${name}_repeat")?.let { it.getString(0).repeat(it.getInt(1)) }

    private fun reply(case: JSONObject, vararg ids: Pair<String, String>): Reply? {
        if (case.getInt("status") == 0) return null
        val headers = case.optJSONObject("headers")?.let { h -> h.keys().asSequence().associateWith(h::getString) }.orEmpty()
        return Reply(case.getInt("status"), ids.fold(case.getString("body")) { body, (name, id) -> body.replace(name, id) }, headers)
    }

    /** The first request gets `first`, the others a good answer. */
    private fun TinyServer.once(path: String, first: (Request) -> Reply?) { answer = { if (it.path == path && asked(path).size == 1) first(it) else receipt(it) } }

    /** What was sent is kept, and the next request leaves when it must and not before. */
    private fun assertWaits(case: JSONObject, phone: Phone, client: Client, path: String, what: String) {
        val server = phone.server
        if (case.getString("do") == "wait") {
            client.flush()
            client.networkIsBack()
            client.toFront()
            phone.pass(case.getLong("seconds") * 1500 - 1)
            assertEquals("$what: too early", 1, server.asked(path).size)
            phone.pass(1)
        } else {
            phone.pass(9_999)
            assertEquals("$what: too early", 1, server.asked(path).size)
            phone.pass(1)
        }
        assertTrue("$what: not sent again", server.asked(path).size > 1)
    }

    @Test fun batch_answers() = each("batch_answers") { case, what ->
        TinyServer().use { server ->
            val phone = Phone(folder.newFolder(), server)
            val client = phone.client()
            client.setConsent(true)
            client.track("x", emptyMap())
            server.once("/v1/batch") { reply(case, "\$batch" to it.json.getString("batch"), "\$event" to it.events[1].getString("event_id")) }
            client.flush()
            val sent = server.batches()[0]
            assertEquals(2, sent.events.size)
            when (case.getString("do")) {
                "delete" -> {
                    assertEquals(what, 0, client.status.waiting)
                    assertEquals(what, case.getLong("dropped"), client.status.dropped.refused)
                    assertNotNull(what, client.status.lastSent)
                    assertEquals(what, 1, server.batches().size)
                }
                "split" -> {
                    assertEquals(what, listOf(2, 1, 1), server.batches().map { it.events.size })
                    assertEquals(what, 0, client.status.waiting)
                }
                else -> {
                    assertEquals(what, 2, client.status.waiting)
                    assertNotNull(what, client.status.problem)
                    assertWaits(case, phone, client, "/v1/batch", what)
                    val again = server.batches()[1]
                    assertNotEquals(sent.json.getString("batch"), again.json.getString("batch"))
                    assertEquals("$what: ID and time stay", sent.events.map { it.toString() }, again.events.take(2).map { it.toString() })
                }
            }
        }
    }

    @Test fun identify_answers() = each("identify_answers") { case, what ->
        TinyServer().use { server ->
            val phone = Phone(folder.newFolder(), server)
            val client = phone.client()
            client.setConsent(true)
            server.once("/v1/identify") { reply(case, "\$visitor" to it.json.getString("visitor")) }
            client.identify(token("7"))
            val asked = { server.asked("/v1/identify") }
            val sent = asked()[0].json
            assertEquals(token("7"), sent.getString("token"))
            when (case.getString("do")) {
                "delete" -> { client.identify(token("7")); assertEquals("$what: linked already", 1, asked().size) }
                "drop", "fresh" -> { phone.pass(3 * MINUTE); assertEquals(what, 1, asked().size); assertNotNull(what, client.status.problem) }
                "new_visitor" -> {
                    assertEquals(what, 2, asked().size)
                    assertNotEquals(what, sent.getString("visitor"), asked()[1].json.getString("visitor"))
                    assertEquals(what, sent.getString("token"), asked()[1].json.getString("token"))
                }
                else -> { assertWaits(case, phone, client, "/v1/identify", what); assertEquals(what, sent.toString(), asked()[1].json.toString()) }
            }
        }
    }

    @Test fun feedback_answers() = each("feedback_answers") { case, what ->
        TinyServer().use { server ->
            val phone = Phone(folder.newFolder(), server)
            val client = phone.client()
            server.once("/v1/feedback") { reply(case, "\$id" to it.json.getString("id")) }
            assertTrue(client.feedback(FeedbackKind.PROBLEM, null, "It crashed"))
            val asked = { server.asked("/v1/feedback") }
            when (case.getString("do")) {
                "delete", "drop" -> { phone.pass(3 * MINUTE); assertEquals(what, 1, asked().size) }
                else -> { assertWaits(case, phone, client, "/v1/feedback", what); assertEquals("$what: the ID stays", asked()[0].body, asked()[1].body) }
            }
        }
    }

    @Test fun config_answers() = each("config_answers") { case, what ->
        TinyServer({ Reply(200, """{"values":{"a":1}}""", mapOf("etag" to "\"old\"")) }).use { server ->
            val phone = Phone(folder.newFolder(), server)
            phone.client()
            server.requests.clear()
            server.answer = { if (server.requests.size == 1) reply(case) else receipt(it) }
            val client = phone.client()
            val asked = { server.asked("/v1/config") }
            assertEquals("\"old\"", asked()[0].headers["if-none-match"])
            phone.controls.apply()
            val saved = case.getString("do") == "save"
            val expected = if (saved) case.getJSONObject("values").toString() else """{"a":1}"""
            assertEquals(what, expected, JSONObject(phone.controls.all()).toString())
            if (saved || case.getString("do") == "keep") {
                assertEquals(what, null, phone.controls.info().problem)
                phone.pass(10_000)
                phone.controls.ask { }
            } else {
                assertNotNull(what, phone.controls.info().problem)
                assertWaits(case, phone, client, "/v1/config", what)
            }
            assertEquals(what, if (saved) case.getString("etag") else "\"old\"", asked()[1].headers["if-none-match"])
        }
    }

    @Test fun config_reads() {
        val group = cases.getJSONObject("config_reads")
        TinyServer({ Reply(200, JSONObject().put("values", group.getJSONObject("values")).toString()) }).use { server ->
            val phone = Phone(folder.newFolder(), server)
            phone.client(ControlSettings(apply = Apply.AT_ONCE))
            val config = phone.controls
            for (read in objects(group.getJSONArray("reads"))) {
                val key = read.getString("key")
                val default = read.get("default")
                val gives = when (read.getString("as")) {
                    "bool" -> config.bool(key, default as Boolean)
                    "text" -> config.text(key, default as String)
                    "number" -> config.double(key, (default as Number).toDouble())
                    "whole_number" -> config.long(key, (default as Number).toLong())
                    else -> config.json(key).toString()
                }
                val expected = read.get("gives").let { if (it is JSONObject) it.toString() else it }
                if (expected is Number) assertEquals("$read", expected.toDouble(), (gives as Number).toDouble(), 0.0) else assertEquals("$read", expected, gives)
            }
        }
    }

    @Test fun events() {
        val phone = Phone(folder.newFolder())
        val client = phone.client()
        client.setConsent(true)
        client.track("first", emptyMap())
        each("events") { case, what ->
            val before = client.status
            val props = case.optJSONObject("props")?.let { p -> p.keys().asSequence().associateWith(p::get) }
                ?: case.repeated("prop")?.let { mapOf("p" to it) }
                ?: case.optInt("prop_nested").takeIf { it > 0 }?.let(::nested) ?: emptyMap()
            client.track(case.repeated("name") ?: case.getString("name"), props)
            val good = case.getBoolean("good")
            assertEquals(what, if (good) 0 else 1, client.status.dropped.invalid - before.dropped.invalid)
            assertEquals(what, if (good) 1 else 0, client.status.waiting - before.waiting)
        }
        phone.server.close()
    }

    @Test fun feedback() = each("feedback") { case, what ->
        TinyServer().use { server ->
            val client = Phone(folder.newFolder(), server).client()
            val message = case.repeated("message") ?: case.getString("message")
            val score = if (case.isNull("score")) null else case.getInt("score")
            val good = case.getBoolean("good")
            assertEquals(what, good, client.feedback(FeedbackKind.valueOf(case.getString("kind").uppercase()), score, message))
            val sent = server.asked("/v1/feedback").map { it.json }
            assertEquals(what, if (good) 1 else 0, sent.size)
            if (good) { assertEquals(what, message, sent[0].getString("message")); assertEquals(what, case.get("score"), sent[0].get("score")) }
        }
    }

    @Test fun waits() = each("waits") { case, _ ->
        val failures = case.getInt("failures")
        assertEquals(case.getLong("from") * 1000, backOff(failures, 0.0))
        assertEquals(case.getLong("to") * 1000, backOff(failures, 1.0))
    }

    /** The table above, seen from outside: the time between two requests. */
    @Test fun waits_of_a_server_that_stays_broken() = TinyServer({ Reply(500) }).use { server ->
        val phone = Phone(folder.newFolder(), server)
        val client = phone.client()
        client.agree(server)
        client.track("x", emptyMap())
        client.flush()
        for (seconds in listOf(10L, 20, 40, 80, 160, 320, 640, 1280, 2560, 3600, 3600)) {
            val before = server.batches().size
            phone.pass(seconds * 1000 - 1)
            assertEquals("$seconds", before, server.batches().size)
            phone.pass(1)
            assertEquals("$seconds", before + 1, server.batches().size)
        }
    }
}
