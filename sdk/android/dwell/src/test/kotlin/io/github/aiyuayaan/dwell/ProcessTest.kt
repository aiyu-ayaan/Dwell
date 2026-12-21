package io.github.aiyuayaan.dwell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowApplication
import java.io.File

/** An app with a second process. Another version of Android, so that this test has an object [Dwell] of its own. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28])
class ProcessTest {
    @Test fun a_second_process_only_reads_saved_controls() {
        val app = RuntimeEnvironment.getApplication()
        ShadowApplication.setProcessName("${app.packageName}:player")
        val folder = File(app.noBackupFilesDir, "dwell").apply { mkdirs() }
        File(folder, "controls.json").writeText("""{"values":{"limit":3},"etag":""}""")
        TinyServer().use { server ->
            Dwell.start(app, DwellConfig(server.url, "app_1"))
            Dwell.setConsent(true)
            Dwell.track("x")
            assertEquals(3L, Dwell.config.long("limit", 7))
            assertFalse(Dwell.feedback(FeedbackKind.IDEA, message = "x"))
            assertEquals("Dwell works only in the main process of the app. Here it only reads saved controls.", Dwell.status().problem)
            assertNull(Dwell.forWorker(app))
            assertEquals(listOf("controls.json"), folder.list()!!.toList())
            Dwell.setConsent(false)
            assertEquals("the main process finds it", listOf("controls.json", "refused"), folder.list()!!.sorted())
            assertEquals(0, server.requests.size)
        }
    }
}
