package io.github.aiyuayaan.dwell

import android.app.Activity
import androidx.work.WorkManager
import androidx.work.testing.TestWorkerBuilder
import androidx.work.testing.WorkManagerTestInitHelper
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** The public object with its real threads, activities and worker. One test, because the object lives as long as the process. */
@RunWith(RobolectricTestRunner::class)
class DwellTest {
    private val app = RuntimeEnvironment.getApplication()

    private fun until(what: String, done: () -> Boolean) {
        val end = System.nanoTime() + TimeUnit.SECONDS.toNanos(20)
        while (!done()) { check(System.nanoTime() < end) { "$what did not happen: ${Dwell.status()}" }; Thread.sleep(5) }
    }

    @Test fun app_and_worker() {
        // Before the start.
        Dwell.setConsent(true); Dwell.track("x"); Dwell.identify("x"); Dwell.reset(); Dwell.flush(); Dwell.setDetails(emptyMap())
        assertFalse(Dwell.feedback(FeedbackKind.IDEA, message = "x"))
        assertEquals("Dwell.start was not called.", Dwell.status().problem)
        assertEquals(5L, Dwell.config.long("x", 5))

        WorkManagerTestInitHelper.initializeTestWorkManager(app)
        shadowOf(app.packageManager).getInternalMutablePackageInfo(app.packageName).versionName = "3.2.1"
        val server = TinyServer({ Thread.sleep(20); receipt(it) })
        Dwell.start(app, DwellConfig(server.url, "app_1"))
        Dwell.start(app, DwellConfig("https://other.example", "app_2"))
        Dwell.setConsent(true)

        // Turning the phone is not leaving.
        val activity = Robolectric.buildActivity(Activity::class.java).setup()
        activity.recreate()
        Dwell.flush()
        until("sending") { Dwell.status().lastSent != null && Dwell.status().waiting == 0 }
        assertEquals(listOf("app_opened"), server.batches().flatMap { it.names })
        assertEquals("3.2.1", server.batches()[0].events[0].getString("version"))
        activity.stop()
        until("leaving") { "app_closed" in server.batches().flatMap { it.names } }
        until("the work") { WorkManager.getInstance(app).getWorkInfosForUniqueWork("dwell-send").get().isNotEmpty() }

        // The app and workers at the same moment.
        val pool = Executors.newFixedThreadPool(8)
        val all = (0 until 400).map { n ->
            pool.submit {
                Dwell.track("n$n")
                if (n % 20 == 0) Dwell.flush()
                if (n % 50 == 0) TestWorkerBuilder.from(app, SendWorker::class.java, pool).build().doWork()
            }
        }
        all.forEach { it.get() }
        TestWorkerBuilder.from(app, SendWorker::class.java, pool).build().doWork()
        until("the rest") { Dwell.status().waiting == 0 }
        val ids = server.batches().flatMap { b -> b.events.filter { it.getString("name").startsWith("n") }.map { it.getString("event_id") } }
        assertEquals(400, ids.size)
        assertEquals("each once", 400, ids.distinct().size)
        assertEquals("one request at a time", 1, server.together.get())
        assertTrue(app.noBackupFilesDir.resolve("dwell/queue.db").exists())
        pool.shutdown()
    }
}
