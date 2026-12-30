package io.github.aiyuayaan.dwell

import android.database.sqlite.SQLiteDatabase
import androidx.work.ExistingWorkPolicy
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

/** What must not get lost when something fails. See docs 07 and 15. */
@RunWith(RobolectricTestRunner::class)
class OutageTest {
    @get:Rule val folder = TemporaryFolder()
    private val server = TinyServer()
    private val phone by lazy { Phone(folder.root, server) }

    private fun agreed(settings: ControlSettings = ControlSettings()) = phone.client(settings).also { it.agree(server) }
    private fun Client.track(name: String) = track(name, emptyMap())
    private fun ids() = server.batches().flatMap { b -> b.events.map { it.getString("event_id") } }

    @Test fun connection_cut_after_the_server_saved_a_batch() {
        val client = agreed()
        client.track("x")
        server.answer = { null }
        client.flush()
        assertEquals(2, client.status.waiting)
        server.answer = ::receipt
        phone.pass(10_000)
        assertEquals(0, client.status.waiting)
        val (first, second) = server.batches().map { b -> b.events.map { it.toString() } }
        assertEquals("the same IDs and times, so they count once", first, second)
    }

    @Test fun login_page_deletes_nothing() {
        server.answer = { Reply(200, "<html>Welcome to the hotel</html>") }
        val client = agreed()
        client.track("x")
        client.feedback(FeedbackKind.IDEA, null, "More colours")
        phone.pass(60 * MINUTE)
        assertEquals(2, client.status.waiting)
        assertTrue(server.batches().isEmpty())
        server.answer = ::receipt
        client.networkIsBack()
        assertEquals(0, client.status.waiting)
        assertEquals(1, server.batches().size)
        assertNull(client.status.problem)
    }

    @Test fun a_killed_process_loses_nothing() {
        server.answer = { null }
        val before = agreed()
        repeat(30) { before.track("x$it") }
        assertEquals(31, before.status.waiting)
        val sent = server.batches()[0].events.map { it.getString("event_id") }
        // No close and no goodbye.
        server.answer = ::receipt
        server.requests.clear()
        val after = phone.client()
        assertTrue("the wait after a failure is kept", server.batches().isEmpty())
        after.networkIsBack()
        assertEquals(31, ids().size)
        assertEquals(sent, ids().take(sent.size))
        assertEquals(0, after.status.waiting)
    }

    @Test fun a_wait_of_the_server_outlives_the_process_and_the_phone() {
        server.answer = { if (it.path == "/v1/batch") Reply(503, "", mapOf("retry-after" to "1000")) else receipt(it) }
        agreed().run { track("x"); flush() }
        assertEquals(1, server.batches().size)
        phone.client().run { toFront(); flush(); networkIsBack() }
        assertEquals(1, server.batches().size)
        phone.pass(100_000)
        // The phone starts again: the forward clock begins at zero.
        phone.run = "2"
        phone.clock = 5_000
        phone.client().flush()
        phone.pass(1_399_999)
        assertEquals(1, server.batches().size)
        phone.pass(1)
        assertEquals(2, server.batches().size)
    }

    @Test fun a_full_queue_reports_exactly_what_was_lost() {
        phone.maxBytes = 20_000
        server.answer = { null }
        val client = agreed()
        client.toFront()
        repeat(500) { client.track("n$it") }
        val waiting = client.status.waiting
        val lost = 501L - waiting
        assertTrue(waiting in 50..200)
        assertEquals(lost, client.status.dropped.full)
        server.answer = ::receipt
        server.requests.clear()
        client.flush()
        val all = server.batches().flatMap { it.events }
        assertEquals("n499", all[waiting - 1].getString("name"))
        val report = all.single { it.getString("name") == "events_dropped" }
        assertEquals("""{"full":$lost,"refused":0,"invalid":0}""", report.getJSONObject("props").toString())
        assertEquals("told once", DwellDropped(), client.status.dropped)
        assertEquals(501L, all.count { it.getString("name") != "events_dropped" } + lost)
    }

    @Test fun ten_megabytes_are_kept() {
        server.answer = { null }
        val client = agreed()
        phone.hold = true
        repeat(1400) { client.track("x", mapOf("p" to "x".repeat(8000))) }
        phone.hold = false
        SQLiteDatabase.openDatabase(File(folder.root, "queue.db").path, null, 0).use {
            assertTrue(android.database.DatabaseUtils.longForQuery(it, "SELECT SUM(size) FROM events", null) in 10_470_000..10_485_760)
        }
        assertEquals(1401L, client.status.waiting + client.status.dropped.full)
    }

    @Test fun a_redirect_is_not_followed() = TinyServer().use { other ->
        for (status in listOf(301, 302, 307, 308)) {
            server.answer = { Reply(status, "", mapOf("location" to other.url + it.path)) }
            val client = agreed()
            client.track("x")
            client.networkIsBack()
            client.flush()
            assertTrue(client.status.waiting > 0)
        }
        assertEquals(0, other.requests.size)
    }

    @Test fun a_start_from_an_activity_on_the_screen_opens_the_app() {
        val build = { org.robolectric.Robolectric.buildActivity(android.app.Activity::class.java) }
        val client = agreed()
        InUse(client, build().create().get())
        assertEquals("not on the screen yet", 0, client.status.waiting)
        val activity = build().setup().get()
        val inUse = InUse(client, activity)
        assertEquals("already on the screen", 1, client.status.waiting)
        inUse.onActivityResumed(activity)
        assertEquals("once", 1, client.status.waiting)
        client.flush()
        assertEquals(listOf("app_opened"), server.batches().single().names)
    }

    @Test fun a_lost_report_of_lost_events_is_not_counted() {
        val client = agreed()
        client.toFront()
        client.track("")
        server.answer = { r -> if (r.names.contains("events_dropped")) Reply(200, """{"batch":"${r.json.getString("batch")}","accepted":0,"refused":["${r.events.single { it.getString("name") == "events_dropped" }.getString("event_id")}"]}""") else receipt(r) }
        client.flush()
        assertEquals(listOf("app_opened"), server.batches()[0].names)
        assertEquals(listOf("events_dropped"), server.batches()[1].names)
        assertEquals(DwellDropped(), client.status.dropped)
    }

    @Test fun dropped_counts_survive_a_restart_and_wait_for_the_front() {
        agreed().run { track(""); track("x"); flush() }
        assertEquals(1L, phone.client().status.dropped.invalid)
        assertFalse("events_dropped" in server.batches().flatMap { it.names })
    }

    @Test fun clock_set_back_a_year_and_corrected() {
        server.answer = { null }
        val client = agreed()
        val year = 365 * 24 * 60 * MINUTE
        client.track("right")
        phone.pass(1000)
        phone.wall -= year
        client.track("wrong")
        phone.pass(1000)
        phone.wall += year
        client.track("right again")
        server.answer = ::receipt
        server.requests.clear()
        phone.pass(5 * MINUTE)
        val batches = server.batches()
        val wrong = batches.single { "wrong" in it.names }
        val right = batches.single { "right" in it.names }
        assertTrue("right again" in right.names)
        // The age is right on the clock that the event was recorded with.
        for (batch in batches) for (event in batch.events) {
            val real = if (batch === wrong) phone.wall - year else phone.wall
            assertTrue(batch.json.getLong("sent_at") <= real)
            assertTrue(batch.json.getLong("sent_at") - event.getLong("ts") in 0..6 * MINUTE)
        }
        assertEquals(START + 1000 - year, wrong.events.single { it.getString("name") == "wrong" }.getLong("ts"))
    }

    @Test fun events_of_an_earlier_start_of_the_phone_take_the_device_clock() {
        server.answer = { null }
        agreed().track("before")
        phone.run = "2"
        phone.clock = 10
        phone.wall += 3 * MINUTE
        val client = phone.client()
        client.track("after")
        server.answer = ::receipt
        server.requests.clear()
        client.flush()
        val (first, second) = server.batches()
        assertEquals(listOf("app_opened", "before"), first.names)
        assertEquals(phone.wall, first.json.getLong("sent_at"))
        assertEquals(listOf("after"), second.names)
    }

    @Test fun a_refused_key_waits_a_day_but_not_for_a_new_key() {
        server.answer = { if (it.headers["x-app-key"] == "old") Reply(401) else receipt(it) }
        val client = phone.client(key = "old")
        client.agree(server)
        client.track("x")
        client.flush()
        phone.pass(20 * 60 * MINUTE)
        assertEquals(1, server.batches().size)
        assertEquals("Dwell refused the app key.", client.status.problem)
        val after = phone.client(key = "new")
        assertEquals(0, after.status.waiting)
        assertEquals(client.run { server.batches()[0].json.getString("install") }, server.batches()[1].json.getString("install"))
    }

    @Test fun identify_409_keeps_waiting_events_with_the_old_visitor() {
        val client = agreed()
        client.track("before")
        server.answer = { if (it.path == "/v1/identify" && server.asked("/v1/identify").size == 1) Reply(409) else receipt(it) }
        client.identify(token("7"))
        client.track("after")
        client.flush()
        val (old, new) = server.asked("/v1/identify").map { it.json.getString("visitor") }
        val events = server.batches().flatMap { it.events }.associate { it.getString("name") to it.getString("visitor") }
        assertEquals(old, events["before"])
        assertEquals(new, events["after"])
        client.identify(token("7"))
        assertEquals(2, server.asked("/v1/identify").size)
    }

    @Test fun a_second_409_and_a_link_of_somebody_who_left_are_dropped() {
        server.answer = { if (it.path == "/v1/identify") Reply(409) else receipt(it) }
        val client = agreed()
        client.identify(token("7"))
        assertEquals(2, server.asked("/v1/identify").size)
        phone.pass(60 * MINUTE)
        assertEquals(2, server.asked("/v1/identify").size)

        server.answer = { null }
        client.identify(token("8"))
        client.reset()
        server.answer = { if (it.path == "/v1/identify") Reply(409) else receipt(it) }
        server.requests.clear()
        client.networkIsBack()
        assertEquals(1, server.asked("/v1/identify").size)
    }

    @Test fun another_person_is_another_visitor() {
        val client = agreed()
        client.identify(token("7"))
        client.identify(token("7", "newer"))
        client.identify(token("8"))
        val visitors = server.asked("/v1/identify").map { it.json.getString("visitor") }
        assertEquals(2, visitors.size)
        assertNotEquals(visitors[0], visitors[1])
        client.identify("not a token")
        assertEquals("The sign-in token cannot be read.", client.status.problem)
    }

    @Test fun a_newer_token_takes_the_place_of_one_that_waits() {
        server.answer = { null }
        val client = agreed()
        client.identify(token("7", "old"))
        client.identify(token("7", "new"))
        server.answer = ::receipt
        server.requests.clear()
        client.networkIsBack()
        assertEquals(listOf(token("7", "new")), server.asked("/v1/identify").map { it.json.getString("token") })
    }

    @Test fun without_consent_nothing_is_kept() {
        val client = phone.client()
        client.toFront()
        client.track("x")
        client.identify(token("7"))
        client.flush()
        phone.pass(60 * MINUTE)
        client.toBack()
        assertEquals(DwellStatus(), client.status)
        assertTrue(server.requests.all { it.path == "/v1/config" })
    }

    @Test fun feedback_says_which_phone_it_was_written_on() {
        phone.client().feedback(FeedbackKind.IDEA, null, "More colours")
        val sent = server.asked("/v1/feedback").single().json
        assertEquals(listOf("android", "16", "Google Pixel 9", "pt-BR"), listOf("system", "system_version", "device", "language").map { sent.getString(it) })
    }

    @Test fun consent_withdrawn_deletes_events_and_links_but_not_feedback() {
        server.answer = { null }
        val client = agreed()
        client.track("x")
        client.identify(token("7"))
        client.feedback(FeedbackKind.RATING, 4, "")
        client.setConsent(false)
        client.track("y")
        assertEquals(0, client.status.waiting)
        server.answer = ::receipt
        server.requests.clear()
        client.networkIsBack()
        assertEquals(listOf("/v1/consent", "/v1/feedback"), server.requests.map { it.path }.filter { it != "/v1/config" })
        // The answer outlives the process, and saying yes again starts with new events.
        val after = phone.client()
        after.track("z")
        assertEquals(0, after.status.waiting)
        after.setConsent(true)
        after.identify(token("7"))
        assertEquals(1, server.asked("/v1/identify").size)
    }

    @Test fun a_refusal_survives_a_kill_in_the_next_moment() {
        server.answer = { null }
        val client = agreed()
        client.toFront()
        client.track("x")
        phone.dead = true
        client.setConsent(false)
        phone.dead = false
        val after = phone.client()
        after.toFront()
        after.track("y")
        assertEquals(0, after.status.waiting)
        server.answer = ::receipt
        server.requests.clear()
        after.networkIsBack()
        phone.pass(60 * MINUTE)
        assertTrue(server.batches().isEmpty())
        after.setConsent(true)
        phone.pass(60 * MINUTE)
        assertEquals("only what came after the new yes", listOf("app_opened"), server.batches().flatMap { it.names }.filter { it != "app_active" })
    }

    @Test fun a_refusal_in_another_process_wins() {
        val client = agreed()
        client.toFront()
        client.track("x")
        Refusal { folder.root }.set(true)
        client.track("y")
        assertEquals(0, client.status.waiting)
        phone.pass(60 * MINUTE)
        assertTrue(server.batches().isEmpty())
    }

    /** What a "no" and then a "yes" leave, when nobody acted on the "no" in between. */
    private fun assertOnlyAfterTheYes(client: Client, expected: List<String>) {
        server.answer = ::receipt
        server.requests.clear()
        client.track("after")
        client.networkIsBack()
        client.flush()
        assertEquals(expected, server.batches().flatMap { it.names })
        assertEquals("nothing is left to act on", listOf<String>(), folder.root.list()!!.filter { it.startsWith("refused") })
    }

    @Test fun a_yes_after_a_no_of_another_process_does_not_bring_back_what_waited() {
        server.answer = { null }
        val client = agreed()
        client.toFront()
        client.track("before")
        phone.hold = true
        client.track("just before")
        Refusal { folder.root }.set(true)
        client.setConsent(true)
        phone.hold = false
        assertOnlyAfterTheYes(client, listOf("app_opened", "after"))
    }

    @Test fun a_yes_at_the_next_start_after_a_no_and_a_kill() {
        server.answer = { null }
        agreed().track("before")
        phone.dead = true
        phone.worker().setConsent(false)
        phone.dead = false
        phone.hold = true
        val client = phone.client()
        client.toFront()
        client.setConsent(true)
        phone.hold = false
        assertOnlyAfterTheYes(client, listOf("app_opened", "after"))
    }

    @Test fun a_kill_right_after_a_no_and_a_yes() {
        server.answer = { null }
        val before = agreed()
        before.track("before")
        phone.dead = true
        before.setConsent(false)
        before.setConsent(true)
        phone.dead = false
        assertOnlyAfterTheYes(phone.client(), listOf("app_opened", "after"))
    }

    @Test fun the_last_of_three_quick_answers_counts() {
        val client = phone.client()
        for (last in listOf(false, true)) {
            phone.hold = true
            client.setConsent(last)
            client.track("x")
            client.setConsent(!last)
            client.track("y")
            client.setConsent(last)
            phone.hold = false
            client.track("z")
            assertEquals(if (last) 2 else 0, client.status.waiting)
        }
    }

    @Test fun the_last_of_two_quick_answers_counts() {
        val client = phone.client()
        phone.hold = true
        client.setConsent(true)
        client.setConsent(false)
        phone.hold = false
        client.track("x")
        assertEquals(0, client.status.waiting)
        phone.hold = true
        client.setConsent(false)
        client.setConsent(true)
        phone.hold = false
        client.track("x")
        assertEquals(2, client.status.waiting)
    }

    @Test fun a_wait_of_no_seconds_is_not_a_reason_to_hurry() {
        server.answer = { Reply(503, "", mapOf("retry-after" to "0")) }
        phone.random = 0.0
        val client = agreed()
        client.track("x")
        client.flush()
        client.flush()
        client.toFront()
        client.networkIsBack()
        phone.pass(999)
        assertEquals(1, server.batches().size)
        phone.pass(1)
        assertEquals(2, server.batches().size)
    }

    @Test fun a_wait_of_the_server_ends_only_by_itself() {
        server.answer = { if (it.path == "/v1/batch") Reply(429, "", mapOf("retry-after" to "600")) else receipt(it) }
        phone.random = 0.0
        val client = agreed()
        client.track("x")
        client.flush()
        for (early in listOf<() -> Unit>(client::flush, client::toBack, client::toFront, client::networkIsBack, { client.drain(true) {} }, { client.identify(token("7")) }, { client.feedback(FeedbackKind.IDEA, null, "x") })) early()
        phone.pass(599_999)
        assertEquals(1, server.requests.count { it.path != "/v1/config" })
        phone.pass(1)
        assertTrue(server.requests.count { it.path != "/v1/config" } > 1)
    }

    @Test fun props_nested_too_deep_are_invalid() {
        val client = agreed()
        val itself = HashMap<String, Any?>().also { it["me"] = it }
        val list = ArrayList<Any?>().also { it.add(it) }
        client.track("good", nested(20))
        client.track("array", mapOf("p" to (1 until 20).fold(1 as Any) { inside, _ -> listOf(inside) }))
        assertEquals(0, client.status.dropped.invalid)
        for (bad in listOf(nested(21), nested(5000), itself, mapOf("p" to list), mapOf("n" to Double.NaN))) client.track("bad", bad)
        assertEquals(5, client.status.dropped.invalid)
        assertEquals(3, client.status.waiting)
    }

    @Test fun props_that_are_no_values_of_json_are_invalid() {
        val client = agreed()
        client.track("good", mapOf("text" to "a", "n" to 1.5, "yes" to true, "none" to null, "list" to listOf(1, "a"), "set" to setOf(1), "group" to mapOf("a" to 1), "numbers" to intArrayOf(1, 2), "letter" to 'a', "json" to JSONObject("{}")))
        assertEquals(0, client.status.dropped.invalid)
        val bad = listOf(FeedbackKind.IDEA, 1 to 2, DwellDropped(), java.util.Date(), Any(), StringBuilder("a"), listOf(FeedbackKind.IDEA), mapOf(1 to 2))
        for (value in bad) client.track("bad", mapOf("p" to value))
        assertEquals(bad.size.toLong(), client.status.dropped.invalid)
        client.flush()
        assertEquals("""{"text":"a","n":1.5,"yes":true,"none":null,"list":[1,"a"],"set":[1],"group":{"a":1},"numbers":[1,2],"letter":"a","json":{}}""", server.batches().single().events.last().getJSONObject("props").toString())
    }

    @Test fun damaged_rows_go_alone_and_are_counted() {
        server.answer = { null }
        agreed().run { repeat(10) { track("x$it") }; feedback(FeedbackKind.IDEA, null, "one"); feedback(FeedbackKind.IDEA, null, "two") }
        SQLiteDatabase.openDatabase(File(folder.root, "queue.db").path, null, 0).use {
            it.execSQL("UPDATE events SET body = '{\"event_id\":' WHERE seq = 1")
            it.execSQL("UPDATE events SET body = x'00ff' WHERE seq = 2")
            it.execSQL("UPDATE events SET body = zeroblob(3000000) WHERE seq = 3")
            it.execSQL("UPDATE events SET ts = 'yesterday' WHERE seq = 4")
            it.execSQL("UPDATE events SET body = replace(body, 'visitor', 'visit') WHERE seq = 5")
            it.execSQL("UPDATE first SET ask = 'SONG' WHERE seq = 1")
            it.execSQL("INSERT INTO first (ask, id, person, text, tries) VALUES ('FEEDBACK', 'x', '', 'x', 0)")
        }
        server.answer = ::receipt
        server.requests.clear()
        val client = phone.client()
        client.networkIsBack()
        assertEquals((4..9).map { "x$it" }, server.batches().flatMap { it.names })
        assertEquals("two", server.asked("/v1/feedback").single().json.getString("message"))
        assertEquals(DwellDropped(invalid = 7), client.status.dropped)
        assertEquals(0, client.status.waiting)
    }

    @Test fun a_damaged_state_does_not_stop_the_library() {
        agreed()
        SQLiteDatabase.openDatabase(File(folder.root, "queue.db").path, null, 0).use {
            for (name in listOf("install", "visitor", "session", "last_clock", "last_wall", "full", "sent")) it.execSQL("INSERT OR REPLACE INTO state VALUES ('$name', 'rubbish')")
            for (name in listOf("pause", "controls_pause")) it.execSQL("INSERT OR REPLACE INTO state VALUES ('$name', '1 a b c server 99999999999999999999')")
        }
        val client = phone.client()
        client.track("x")
        client.flush()
        val batch = server.batches().single()
        assertEquals(listOf("app_opened", "x"), batch.names)
        assertTrue(isId(batch.json.getString("install")))
        assertNull(client.status.problem)
    }

    @Test fun a_damaged_database_is_replaced() {
        agreed()
        File(folder.root, "queue.db").writeText("this is not a database at all, but it is long enough to be read as one ".repeat(100))
        val client = agreed()
        client.track("x")
        client.flush()
        assertEquals(listOf("app_opened", "x"), server.batches().single().names)
    }

    /** What random bytes on some pages of 4096 leave of 600 events. */
    private fun afterDamage(pages: IntRange): Client {
        server.answer = { null }
        agreed().run { repeat(599) { track("x$it") }; feedback(FeedbackKind.IDEA, null, "one") }
        java.io.RandomAccessFile(File(folder.root, "queue.db"), "rw").use {
            it.seek((pages.first - 1) * 4096L)
            it.write(java.util.Random(1).run { ByteArray(pages.count() * 4096).also(::nextBytes) })
        }
        server.answer = ::receipt
        server.requests.clear()
        return phone.client().also { it.networkIsBack() }
    }

    @Test fun damaged_pages_cost_only_what_was_on_them() {
        val client = afterDamage(10..12)
        assertNull(client.status.problem)
        assertFalse(client.status.inMemory)
        assertTrue("${ids().size}", ids().size in 500..599)
        assertEquals("the rest is counted", 600L, ids().size + client.status.dropped.invalid)
        assertEquals("one", server.asked("/v1/feedback").single().json.getString("message"))
        client.track("after")
        assertEquals("consent is kept", 1, client.status.waiting)
        phone.client()
        assertEquals("the new file is whole", 601L, ids().size + client.status.dropped.invalid)
    }

    @Test fun without_a_readable_answer_about_consent_it_is_no() {
        val client = afterDamage(2..12)
        assertNull(client.status.problem)
        client.track("after")
        assertEquals(0, client.status.waiting)
        assertTrue(server.batches().isEmpty())
        assertTrue(client.status.dropped.invalid > 0)
        client.setConsent(true)
        client.track("x")
        client.flush()
        assertEquals(listOf("app_opened", "x"), server.batches().single().names)
    }

    @Test fun damage_while_the_app_runs() {
        server.answer = { null }
        val client = agreed()
        repeat(600) { client.track("x$it") }
        java.io.RandomAccessFile(File(folder.root, "queue.db"), "rw").use {
            it.seek(4 * 4096L)
            it.write(ByteArray(20 * 4096) { 7 })
            // The number by which SQLite sees that what it remembers of the file is old.
            it.seek(24)
            it.writeInt(1_000_000)
        }
        client.track("after")
        client.feedback(FeedbackKind.IDEA, null, "one")
        server.answer = ::receipt
        client.networkIsBack()
        assertTrue("after" in server.batches().flatMap { it.names })
        assertEquals("one", server.asked("/v1/feedback").last().json.getString("message"))
    }

    @Test fun the_own_computer_is_not_asked_through_a_proxy() {
        val before = listOf("http.proxyHost", "http.proxyPort", "http.nonProxyHosts").associateWith(System::getProperty)
        System.setProperty("http.proxyHost", "127.0.0.1")
        System.setProperty("http.proxyPort", "1")
        System.setProperty("http.nonProxyHosts", "")
        try {
            val client = agreed()
            client.track("x")
            client.flush()
            assertEquals(0, client.status.waiting)
        } finally {
            before.forEach { (name, value) -> if (value == null) System.clearProperty(name) else System.setProperty(name, value) }
        }
    }

    @Test fun reset_while_events_wait_keeps_their_visitor() {
        val client = agreed()
        client.track("before")
        client.reset()
        client.track("after")
        client.flush()
        val events = server.batches().flatMap { it.events }
        val before = events.single { it.getString("name") == "before" }
        val after = events.single { it.getString("name") == "after" }
        assertNotEquals(before.getString("visitor"), after.getString("visitor"))
        assertNotEquals(before.getString("session"), after.getString("session"))
        assertEquals(1, server.batches().map { it.json.getString("install") }.distinct().size)
    }

    @Test fun storage_that_cannot_be_used() {
        File(folder.root, "queue.db").mkdirs()
        val client = agreed()
        client.track("x")
        assertTrue(client.status.inMemory)
        client.flush()
        assertEquals(listOf("app_opened", "x"), server.batches().single().names)
    }

    @Test fun storage_that_fails_later_keeps_what_waits_and_what_was_decided() {
        val client = agreed()
        client.track("before")
        val disk = File(folder.root, "queue.db")
        SQLiteDatabase.openDatabase(disk.path, null, 0).use { it.execSQL("CREATE TRIGGER full BEFORE INSERT ON events BEGIN SELECT RAISE(FAIL, 'the disk is full'); END") }
        client.track("after")
        assertTrue(client.status.inMemory)
        client.flush()
        assertEquals(listOf("app_opened", "before", "after"), server.batches().single().names)
        // What still lies on the disk belongs to the person who signed out.
        client.reset()
        assertFalse(disk.exists())
    }

    @Test fun a_burst_keeps_its_order_and_the_place_of_what_comes_between() {
        val client = agreed()
        client.toFront()
        client.flush()
        phone.hold = true
        repeat(700) { client.track("a") }
        client.track("")
        client.reset()
        repeat(700) { client.track("b") }
        phone.hold = false
        assertEquals(1L, client.status.dropped.invalid + server.batches().flatMap { it.events }.filter { it.getString("name") == "events_dropped" }.sumOf { it.getJSONObject("props").getLong("invalid") })
        client.flush()
        val events = server.batches().flatMap { it.events }.filter { it.getString("name") in "ab" }
        assertEquals("a".repeat(700) + "b".repeat(700), events.joinToString("") { it.getString("name") })
        assertEquals("another visitor after the sign-out", listOf(1, 1), events.groupBy { it.getString("name") }.values.map { all -> all.distinctBy { it.getString("visitor") }.size })
        assertNotEquals(events.first().getString("visitor"), events.last().getString("visitor"))
        for (visit in events.groupBy { it.getString("session") }.values) visit.map { it.getLong("ts") }.let { assertEquals("each its own time", it.sorted().distinct(), it) }
        assertEquals(0, client.status.waiting)
    }

    @Test fun a_burst_goes_on_in_memory_when_the_storage_fails() {
        val client = agreed()
        SQLiteDatabase.openDatabase(File(folder.root, "queue.db").path, null, 0).use { it.execSQL("CREATE TRIGGER full BEFORE INSERT ON events WHEN NEW.name = 'x3' BEGIN SELECT RAISE(FAIL, 'the disk is full'); END") }
        phone.hold = true
        repeat(6) { client.track("x$it") }
        phone.hold = false
        client.flush()
        assertEquals(listOf("app_opened") + (0..5).map { "x$it" }, server.batches().flatMap { it.names })
    }

    @Test fun batches_hold_at_most_500_events_and_900_kilobytes() {
        server.answer = { null }
        val client = agreed()
        repeat(1099) { client.track("x") }
        server.answer = ::receipt
        server.requests.clear()
        client.networkIsBack()
        assertEquals(listOf(500, 500, 100), server.batches().map { it.events.size })
        server.answer = { null }
        repeat(300) { client.track("big", mapOf("p" to "x".repeat(8000))) }
        server.answer = ::receipt
        server.requests.clear()
        client.networkIsBack()
        assertTrue(server.batches().all { it.body.length <= 901_000 })
        assertEquals(300, server.batches().sumOf { it.events.size })
    }

    @Test fun sends_at_20_events_after_30_seconds_and_at_the_end() {
        val client = agreed()
        client.track("a")
        phone.pass(29_999)
        assertEquals(0, server.batches().size)
        phone.pass(1)
        assertEquals(1, server.batches().size)
        repeat(19) { client.track("b") }
        assertEquals(1, server.batches().size)
        client.track("b")
        assertEquals(2, server.batches().size)
        client.toFront()
        client.toBack()
        assertEquals(3, server.batches().size)
        assertEquals(ExistingWorkPolicy.REPLACE, phone.works.last().first)
    }

    @Test fun the_worker_sends_without_the_app_and_says_how_long_to_wait() {
        server.answer = { null }
        agreed().track("x")
        var left: Long? = -1
        phone.worker().drain(true) { left = it }
        assertEquals(10_000L, left)
        server.answer = ::receipt
        phone.worker().drain(true) { left = it }
        assertNull(left)
        assertEquals(0, phone.worker().status.waiting)
        assertNotNull(server.batches().last().headers["x-app-key"])
    }

    @Test fun addresses() {
        for (good in listOf("https://dwell.example.com", "https://a.example/dwell/", "http://localhost:1", "http://127.0.0.1", "http://10.0.2.2:18080")) assertEquals(good.trimEnd('/'), usable(good))
        for (bad in listOf("http://dwell.example.com", "http://localhost.example.com", "ftp://a.example", "dwell", "", "https://")) assertNull(bad, usable(bad))
        val client = phone.client(url = "http://dwell.example.com")
        client.setConsent(true)
        client.track("x")
        client.flush()
        assertEquals(2, client.status.waiting)
        assertNotNull(client.status.problem)
    }

    @Test fun an_answer_without_end_is_not_read() {
        server.answer = { Reply(200, """{"batch":"${JSONObject(it.body).optString("batch")}","x":"${"x".repeat(1_100_000)}"}""") }
        val client = agreed()
        client.track("x")
        client.flush()
        assertEquals(2, client.status.waiting)
    }
}
