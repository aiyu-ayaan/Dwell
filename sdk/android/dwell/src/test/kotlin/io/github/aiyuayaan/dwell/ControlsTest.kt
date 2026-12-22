package io.github.aiyuayaan.dwell

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

@RunWith(RobolectricTestRunner::class)
class ControlsTest {
    @get:Rule val folder = TemporaryFolder()
    private var values = """{"limit":1}"""
    private val server = TinyServer({ if (it.path == "/v1/config") Reply(200, """{"values":$values}""", mapOf("etag" to "\"$values\"")) else receipt(it) })
    private val phone by lazy { Phone(folder.root, server) }
    private val config get() = phone.controls
    private fun asked() = server.asked("/v1/config")
    private fun refresh(): Refresh? { var found: Refresh? = null; config.ask { found = it }; return found }

    @Test fun new_values_wait_for_the_next_start_or_apply() {
        phone.client(ControlSettings(defaults = mapOf("limit" to 20, "color" to "red")))
        assertEquals("the call comes first", 7L, config.long("limit", 7))
        assertEquals("then the settings", 20L, config.long("limit"))
        assertEquals(Source.DEFAULT, config.source("limit"))
        assertTrue(config.info().newValuesWait)

        phone.client()
        assertEquals("the next start", 1L, config.long("limit", 7))
        assertEquals(Source.SERVER, config.source("limit"))
        assertEquals(Source.NONE, config.source("color"))
        assertEquals("nothing", config.text("color", "nothing"))
        assertFalse(config.info().newValuesWait)
        assertFalse(config.apply())

        values = """{"limit":2,"new":{"a":[1]}}"""
        val told = ArrayList<Set<String>>()
        val stop = config.onChange { told += it }
        phone.pass(10_000)
        assertEquals(Refresh.CHANGED, refresh())
        assertEquals(1L, config.long("limit"))
        assertTrue(config.apply())
        assertEquals(2L, config.long("limit"))
        assertEquals(listOf(setOf("limit", "new")), told)
        assertEquals("""{"limit":2,"new":{"a":[1]}}""", JSONObject(config.all()).toString())
        (config.json("new") as JSONObject).put("a", 5)
        assertEquals("a copy", """{"a":[1]}""", config.json("new").toString())

        stop.close()
        values = "{}"
        phone.pass(10_000)
        refresh()
        config.apply()
        assertEquals("a control that is gone has no value", 7L, config.long("limit", 7))
        assertEquals(1, told.size)
    }

    @Test fun at_once() {
        phone.client(ControlSettings(apply = Apply.AT_ONCE))
        assertEquals(1L, config.long("limit"))
        assertFalse(config.info().newValuesWait)
    }

    @Test fun asks_on_the_interval_only_while_in_use() {
        val client = phone.client(ControlSettings(refreshSeconds = 1))
        assertEquals(1, asked().size)
        phone.pass(60 * MINUTE)
        assertEquals("not in the background", 1, asked().size)
        client.toFront()
        assertEquals("back after more than the interval", 2, asked().size)
        phone.pass(3 * MINUTE)
        assertEquals("at least 60 seconds", 5, asked().size)
        client.toBack()
        client.toFront()
        assertEquals("back within the interval", 5, asked().size)
    }

    @Test fun debug_allows_10_seconds() {
        phone.client(ControlSettings(refreshSeconds = 1, debug = true)).toFront()
        phone.pass(60_000)
        assertEquals(7, asked().size)
    }

    @Test fun details_and_language() {
        val client = phone.client(ControlSettings(details = mapOf("plan" to "pro", "bad" to listOf(1), "none" to null)))
        assertEquals("""{"plan":"pro"}""", asked()[0].json.getJSONObject("details").toString())
        assertEquals(listOf("pt-BR", "android", "16", "2.1.0"), listOf("language", "system", "system_version", "version").map { asked()[0].json.getString(it) })
        client.setDetails(mapOf("plan" to "pro"))
        assertEquals(1, asked().size)
        client.setDetails(mapOf("plan" to "free"))
        assertEquals("free", asked()[1].json.getJSONObject("details").getString("plan"))
        phone.language = "de"
        client.toFront()
        assertEquals("de", asked()[2].json.getString("language"))
    }

    @Test fun limits_of_the_settings() {
        for ((set, counts) in listOf(300 to 30_000L, 0 to 1_000L, 7 to 7_000L)) {
            phone.waits.clear()
            phone.client(ControlSettings(timeoutSeconds = set, details = (1..150).associate { "d$it" to it }))
            assertTrue("$set", counts in phone.waits)
            assertEquals(100, asked().last().json.getJSONObject("details").length())
        }
    }

    @Test fun refresh_says_what_it_found() {
        assertEquals(Refresh.FAILED, refresh())
        phone.client()
        assertEquals("just asked", Refresh.WAITING, refresh())
        phone.pass(10_000)
        assertEquals(Refresh.SAME, refresh())
        phone.pass(10_000)
        server.answer = { Reply(500) }
        assertEquals(Refresh.FAILED, refresh())
        server.answer = { Reply(429, "", mapOf("retry-after" to "100")) }
        phone.pass(10_000)
        phone.pass(10_000)
        val before = asked().size
        assertEquals("Dwell asked to wait", Refresh.WAITING, refresh())
        assertEquals(before, asked().size)
        assertEquals("Dwell is busy and asked to wait.", config.info().problem)
    }

    @Test fun a_value_nested_too_deep_counts_as_missing_and_the_others_stay() {
        fun deep(levels: Int) = "[".repeat(levels) + "]".repeat(levels)
        for (levels in listOf(101, 400)) {
            values = """{"limit":$levels,"deep":${deep(levels)},"most":${deep(100)}}"""
            phone.client(ControlSettings(apply = Apply.AT_ONCE))
            phone.pass(10_000)
            assertEquals("$levels", Refresh.SAME, refresh())
            assertEquals(listOf(levels.toLong(), 5L), listOf(config.long("limit"), config.long("deep", 5)))
            assertEquals(setOf("limit", "most"), config.all().keys)
            assertEquals(listOf("controls.json", "queue.db"), folder.root.list()!!.filter { "journal" !in it }.sorted())
        }
        // No parser reads this one, but whoever asked is told.
        values = """{"limit":1,"deep":${deep(200_000)}}"""
        phone.pass(10_000)
        assertEquals(Refresh.FAILED, refresh())
        assertEquals(400L, config.long("limit"))
    }

    @Test fun a_broken_file_gives_the_defaults_and_the_next_answer_repairs_it() {
        phone.client()
        File(folder.root, "controls.json").writeText("""{"values":{"limit":""")
        phone.client()
        assertNull("no ETag without its values", asked()[1].headers["if-none-match"])
        phone.client()
        assertEquals(1L, config.long("limit"))
    }

    @Test fun defaults_from_the_file_of_the_admin_app() {
        val defaults = ControlSettings.fromJson("""{"a": true, "b": 1.5, "c": {"x": 1}}""")
        phone.client(ControlSettings(defaults = defaults))
        assertEquals(true, config.bool("a"))
        assertEquals(1.5, config.double("b"), 0.0)
        assertEquals("""{"x":1}""", config.json("c").toString())
        assertEquals(emptyMap<String, Any?>(), ControlSettings.fromJson("nothing"))
    }

    @Test fun before_start_every_read_gives_its_default() {
        val config = DwellControls()
        assertEquals(listOf(true, "a", 1L, 2.0, null, false), listOf(config.bool("x", true), config.text("x", "a"), config.long("x", 1), config.double("x", 2.0), config.json("x"), config.bool("x")))
        assertFalse(config.apply())
    }
}
