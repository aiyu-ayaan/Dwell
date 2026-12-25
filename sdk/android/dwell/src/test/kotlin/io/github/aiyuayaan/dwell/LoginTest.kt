package io.github.aiyuayaan.dwell

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

/** Following the login of the app, and choices about consent: the cases in contract/cases.json and the rest. */
@RunWith(RobolectricTestRunner::class)
class LoginTest {
    @get:Rule val folder = TemporaryFolder()
    private val cases = JSONObject(File(System.getProperty("dwell.cases")!!).readText())
    private fun each(group: String, check: (JSONObject, String) -> Unit) = cases.getJSONArray(group).let { all ->
        (0 until all.length()).map(all::getJSONObject).forEach { check(it, "$group: ${it.getString("case")}") }
    }

    /** A login service whose answer the test changes. */
    private class Service {
        var who: DwellWho = DwellWho.Unknown
        val fresh = ArrayList<Boolean>()
        val login = DwellLogin { wantsFresh, answer -> fresh += wantsFresh; answer(who) }
    }
    private fun says(name: String): DwellWho = when (name) {
        "nobody" -> DwellWho.Nobody
        "unknown" -> DwellWho.Unknown
        "not a token" -> DwellWho.Token(name)
        else -> DwellWho.Token(token(name))
    }
    private fun Client.say(service: Service, name: String) { service.who = says(name); loginChanged() }
    private fun TinyServer.links() = asked("/v1/identify")
    private fun TinyServer.visitorOfNextEvent(client: Client): String {
        client.track("probe", emptyMap())
        client.flush()
        return batches().last().events.last().getString("visitor")
    }

    @Test fun logins() = each("logins") { case, what ->
        TinyServer().use { server ->
            val service = Service()
            val client = Phone(folder.newFolder(), server).client(login = service.login)
            client.setConsent(true)
            if (!case.isNull("before")) client.say(service, case.getString("before"))
            if (case.has("refused")) {
                server.answer = { if (it.path == "/v1/identify") Reply(403, "{}") else receipt(it) }
                client.say(service, case.getString("refused"))
                server.answer = ::receipt
            }
            val before = server.visitorOfNextEvent(client)
            val links = server.links().size
            client.say(service, case.getString("says"))
            val sent = server.links().drop(links)
            val after = server.visitorOfNextEvent(client)
            val does = case.getString("do")
            assertEquals(what, if (does.endsWith("link")) 1 else 0, sent.size)
            if (does.startsWith("new_visitor")) assertNotEquals(what, before, after) else assertEquals(what, before, after)
            sent.forEach { assertEquals(what, after, it.json.getString("visitor")) }
        }
    }

    @Test fun a_login_is_asked_once_for_a_fresh_token() = each("identify_answers") { case, what ->
        val does = case.getString("do")
        if (does != "fresh" && does != "drop") return@each
        TinyServer().use { server ->
            server.answer = { if (it.path == "/v1/identify") Reply(case.getInt("status"), case.getString("body")) else receipt(it) }
            val service = Service()
            val client = Phone(folder.newFolder(), server).client(login = service.login)
            client.setConsent(true)
            client.say(service, "7")
            val times = if (does == "fresh") 2 else 1
            assertEquals(what, times, server.links().size)
            assertEquals(what, does == "fresh", service.fresh.last())
            assertEquals(what, false, client.status.needsToken)
            assertEquals(what, 0, client.status.messages)
            assertNotNull(what, client.status.problem)
            client.say(service, "7")
            assertEquals("not the same person again: $what", times, server.links().size)
        }
    }

    @Test fun consent_answers() = each("consent_answers") { case, what ->
        TinyServer().use { server ->
            server.answer = {
                if (it.path == "/v1/consent" && server.asked("/v1/consent").size == 1)
                    Reply(case.getInt("status"), case.getString("body").replace("\$install", it.json.getString("install")),
                        case.optJSONObject("headers")?.let { h -> h.keys().asSequence().associateWith(h::getString) }.orEmpty())
                else receipt(it)
            }
            val phone = Phone(folder.newFolder(), server)
            val client = phone.client()
            client.setConsent(true)
            val no = case.optJSONArray("refused")?.let { r -> (0 until r.length()).any { r.getString(it) == "analytics" } } == true
            when (case.getString("do")) {
                "delete" -> assertEquals(what, listOf(0, null, !no, no), client.status.run { listOf(messages, problem, consent, refusedElsewhere) })
                "drop" -> { assertEquals(what, 0, client.status.messages); assertNotNull(what, client.status.problem); assertEquals(what, true, client.status.consent) }
                else -> {
                    assertEquals(what, 1, client.status.messages)
                    phone.pass(if (case.getString("do") == "wait") case.getLong("seconds") * 1500 else 10_000)
                    assertEquals(what, 2, server.asked("/v1/consent").size)
                    assertEquals(what, 0, client.status.messages)
                }
            }
        }
    }

    @Test fun without_consent_the_login_is_never_asked() {
        val service = Service()
        val client = Phone(folder.newFolder()).client(login = service.login)
        client.toFront()
        client.loginChanged()
        assertEquals(0, service.fresh.size)
        client.setConsent(true)
        assertEquals(1, service.fresh.size)
    }

    @Test fun it_is_asked_again_after_5_minutes_in_front_and_identify_does_nothing() {
        val service = Service()
        val phone = Phone(folder.newFolder())
        val client = phone.client(login = service.login)
        client.setConsent(true)
        client.toFront()
        val asked = service.fresh.size
        phone.pass(5 * MINUTE)
        assertEquals(asked + 1, service.fresh.size)
        client.identify(token("7"))
        assertEquals(0, phone.server.links().size)
        assertNotNull(client.status.problem)
    }

    @Test fun a_login_that_never_answers_is_asked_again_and_a_late_answer_does_not_count() {
        val answers = ArrayList<(DwellWho) -> Unit>()
        val phone = Phone(folder.newFolder())
        val client = phone.client(login = DwellLogin { _, answer -> answers += answer })
        client.setConsent(true)
        client.toFront()
        client.loginChanged()
        assertEquals(1, answers.size)
        phone.pass(10_000)
        assertEquals(2, answers.size)
        answers[0](DwellWho.Token(token("7")))
        assertEquals(0, phone.server.links().size)
        answers[1](DwellWho.Token(token("7")))
        assertEquals(1, phone.server.links().size)
    }

    @Test fun a_no_leaves_the_device_and_a_number_is_no_sub() {
        val phone = Phone(folder.newFolder())
        val client = phone.client()
        client.setConsent(true)
        client.setConsent(false)
        assertEquals(listOf(true, false), phone.server.asked("/v1/consent").map { it.json.getJSONArray("choices").getJSONObject(0).getBoolean("agreed") })
        client.setConsent(false)
        assertEquals("the same answer is not sent again", 2, phone.server.asked("/v1/consent").size)
        assertNull(person("e30.eyJzdWIiOjd9.x"))
    }
}
