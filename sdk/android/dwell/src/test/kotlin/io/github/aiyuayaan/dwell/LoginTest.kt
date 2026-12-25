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

    private fun TinyServer.choices() = asked("/v1/consent").map { it.json.getJSONArray("choices").getJSONObject(0).getBoolean("agreed") }

    @Test fun a_yes_right_after_a_no_stays_a_yes_also_after_a_kill() {
        val phone = Phone(folder.newFolder())
        val first = phone.client()
        first.setConsent(true)
        phone.dead = true
        first.setConsent(false)
        first.setConsent(true)
        phone.dead = false
        val next = phone.client()
        assertEquals(true, phone.server.choices().last())
        assertEquals(true, next.status.consent)
    }

    @Test fun a_no_keeps_the_time_at_which_it_was_said() {
        val phone = Phone(folder.newFolder())
        val client = phone.client()
        client.setConsent(true)
        phone.hold = true
        client.setConsent(false)
        phone.wall += 5_000; phone.clock += 5_000
        client.setConsent(true)
        phone.hold = false
        val at = phone.server.asked("/v1/consent").map { it.json.getJSONArray("choices").getJSONObject(0).getLong("at") }
        assertEquals(true, phone.server.choices().last())
        assertEquals("the yes is the newest", at.max(), at.last())
    }

    @Test fun a_saved_token_does_not_count_as_the_fresh_one() {
        val phone = Phone(folder.newFolder())
        val server = phone.server
        phone.client().also { server.answer = { r -> if (r.path == "/v1/identify") Reply(503) else receipt(r) }; it.agree(server); it.identify(token("7")) }
        server.answer = { r -> if (r.path == "/v1/identify" && r.json.getString("token") == token("7")) Reply(403, """{"error":"expired"}""") else receipt(r) }
        val answers = ArrayList<Pair<Boolean, (DwellWho) -> Unit>>()
        phone.pass(60 * MINUTE)
        val client = phone.client(login = DwellLogin { fresh, answer -> answers += fresh to answer })
        client.flush()
        answers[0].second(DwellWho.Token(token("7")))
        assertEquals("asked for a fresh one", true, answers.last().first)
        answers.last().second(DwellWho.Token(token("7", "new")))
        assertEquals(token("7", "new"), server.links().last().json.getString("token"))
        assertEquals(0, client.status.messages)
    }

    @Test fun after_a_no_from_elsewhere_identify_still_takes_the_next_person() {
        val phone = Phone(folder.newFolder())
        val server = phone.server
        val client = phone.client()
        client.setConsent(true)
        server.answer = { r -> if (r.path == "/v1/identify") Reply(200, """{"visitor":"${r.json.getString("visitor")}","refused_purposes":["analytics"]}""") else receipt(r) }
        client.identify(token("anna"))
        assertEquals(true, client.status.refusedElsewhere)
        server.answer = ::receipt
        client.identify(token("ben"))
        assertEquals(false, client.status.refusedElsewhere)
        assertEquals(2, server.links().size)
    }

    @Test fun the_expired_token_of_who_signs_out_is_not_sent_again() {
        val phone = Phone(folder.newFolder())
        val server = phone.server
        val service = Service()
        server.answer = { r -> if (r.path == "/v1/identify") Reply(403, """{"error":"expired"}""") else receipt(r) }
        var silent = false
        val client = phone.client(login = DwellLogin { fresh, answer -> if (!silent || !fresh) service.login.ask(fresh, answer) })
        client.setConsent(true)
        silent = true
        client.say(service, "7")
        assertEquals(true, client.status.needsToken)
        val sent = server.links().size
        phone.pass(10_000)
        silent = false
        client.say(service, "nobody")
        client.flush()
        assertEquals(sent, server.links().size)
        assertEquals(null, client.status.problem)
    }
}
