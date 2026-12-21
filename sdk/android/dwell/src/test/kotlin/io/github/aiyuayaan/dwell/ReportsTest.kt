package io.github.aiyuayaan.dwell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** What Overview and Reports get: a known day, counted by hand. */
@RunWith(RobolectricTestRunner::class)
class ReportsTest {
    @get:Rule val folder = TemporaryFolder()
    private val phone by lazy { Phone(folder.root) }
    private fun Client.track(name: String) = track(name, emptyMap())

    /** Visits as lists of `minute:name`. */
    private fun visits() = phone.server.batches().flatMap { it.events }.groupBy { it.getString("session") }.values
        .map { visit -> visit.map { "${(it.getLong("ts") - START) / MINUTE}:${it.getString("name")}" } }

    @Test fun a_known_day_of_use() {
        var client = phone.client()
        client.setConsent(true)
        client.track("ready")                          // 0, from Application.onCreate
        client.toFront()
        phone.pass(10 * MINUTE)                        // reads for 10 minutes
        client.track("exported")                       // 10
        phone.pass(2 * MINUTE)
        client.toBack()                                // 12
        phone.pass(29 * MINUTE)
        client.toFront()                               // 41, the same visit
        phone.pass(3 * MINUTE)
        client.toBack()                                // 44
        phone.pass(20 * MINUTE)
        client.track("synced")                         // 64, in the background, still the same visit
        phone.pass(30 * MINUTE)
        client.track("synced")                         // 94, a visit of its own without app_opened
        phone.version = "2.2.0"
        phone.pass(40 * MINUTE)
        client = phone.client()                        // 134, an update started the app again
        client.toFront()
        phone.pass(MINUTE)
        client.toBack()                                // 135
        phone.pass(60 * MINUTE)

        assertEquals(
            listOf(
                listOf("0:app_opened", "0:ready", "4:app_active", "8:app_active", "10:exported", "12:app_closed", "41:app_opened", "44:app_closed", "64:synced"),
                listOf("94:synced"),
                listOf("134:app_opened", "135:app_closed"),
            ),
            visits(),
        )
        val events = phone.server.batches().flatMap { it.events }
        assertEquals("one person", 1, events.map { it.getString("visitor") }.distinct().size)
        assertEquals(12, events.map { it.getString("event_id") }.distinct().size)
        assertEquals(listOf(10, 2), listOf("2.1.0", "2.2.0").map { v -> events.count { it.getString("version") == v } })
        assertEquals(0, client.status.waiting)
    }

    /** Milliseconds since the start. */
    private fun times() = phone.server.batches().flatMap { it.events }.map { "${it.getLong("ts") - START}:${it.getString("name")}" }

    @Test fun every_event_of_a_visit_has_a_time_of_its_own() {
        val client = phone.client()
        client.setConsent(true)
        client.track("a")
        client.track("b")
        client.toFront()
        client.track("c")
        phone.pass(40 * MINUTE)
        client.toBack()
        client.toFront()
        client.track("d")
        client.flush()
        val active = (1..10).map { "${it * 4 * MINUTE + 2}:app_active" }
        val end = 40 * MINUTE
        assertEquals(listOf("-1:app_opened", "0:a", "1:b", "2:c") + active.dropLast(1) + listOf("$end:app_closed", "${end + 1}:d"), times())
        for (batch in phone.server.batches()) for (event in batch.events) assertTrue(batch.json.getLong("sent_at") - event.getLong("ts") >= -3)
    }

    @Test fun a_clock_that_was_set_back_is_left_as_it_is() {
        val client = phone.client()
        client.setConsent(true)
        client.track("a")
        phone.pass(5)
        phone.wall -= 60 * MINUTE
        client.track("b")
        client.flush()
        assertEquals(listOf("-1:app_opened", "0:a", "${5 - 60 * MINUTE}:b"), times())
    }

    @Test fun back_within_10_seconds_is_not_opening_it_again() {
        val client = phone.client()
        client.setConsent(true)
        client.toFront()
        phone.pass(1000)
        client.toBack()
        phone.pass(9_999)
        client.toFront()
        phone.pass(1)
        client.toBack()
        phone.pass(10_000)
        client.toFront()
        client.flush()
        assertEquals(listOf("0:app_opened", "1000:app_closed", "11000:app_closed", "21000:app_opened"), times())
    }

    @Test fun a_visit_goes_on_after_a_restart_within_half_an_hour() {
        phone.client().run { setConsent(true); toFront(); phone.pass(MINUTE); toBack() }
        phone.pass(30 * MINUTE - 1)
        phone.client().run { toFront(); phone.pass(MINUTE); toBack() }
        phone.pass(30 * MINUTE)
        phone.client().run { toFront(); phone.pass(MINUTE); toBack() }
        phone.pass(MINUTE)
        assertEquals(listOf(4, 2), visits().map { it.size })
    }

    @Test fun agreeing_while_the_app_is_open_begins_the_visit() {
        val client = phone.client()
        client.toFront()
        phone.pass(5 * MINUTE)
        client.setConsent(true)
        client.track("x")
        client.toBack()
        assertEquals(listOf(listOf("5:app_opened", "5:x", "5:app_closed")), visits())
    }

    @Test fun after_sign_out_the_open_app_begins_a_visit_of_the_next_person() {
        val client = phone.client()
        client.setConsent(true)
        client.toFront()
        client.reset()
        client.toBack()
        client.toFront()
        phone.pass(MINUTE)
        assertEquals(listOf(listOf("0:app_opened"), listOf("0:app_opened")), visits())
    }
}
