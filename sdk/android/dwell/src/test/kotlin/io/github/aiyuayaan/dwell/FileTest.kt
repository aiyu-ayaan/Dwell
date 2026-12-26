package io.github.aiyuayaan.dwell

import android.content.pm.Signature
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** dwell-services.json, see contract/README.md. */
@RunWith(RobolectricTestRunner::class)
class FileTest {
    @Test @Config(sdk = [27]) fun theBuildIsSaidByItsPackageAndCertificate() {
        val app = RuntimeEnvironment.getApplication()
        @Suppress("DEPRECATION")
        shadowOf(app.packageManager).getInternalMutablePackageInfo(app.packageName).signatures = arrayOf(Signature(byteArrayOf(1, 2, 3)))
        assertEquals(mapOf("x-android-package" to app.packageName, "x-android-cert" to "039058c6f2c0cb492c533b0a4d14ef77cc0f78abccced5287d84a1a2011cfb81"), signedBy(app))
    }

    @Test fun theFileIsReadAndABrokenOneIsNotUsed() {
        val read = fromFile("""{"app":"A","url":"https://d.example","appKey":"app_1","later":2}""", ControlSettings(), null)!!
        assertEquals("https://d.example" to "app_1", read.url to read.appKey)
        for (broken in listOf("", "[]", """{"url":"https://d.example"}""")) assertNull(fromFile(broken, ControlSettings(), null))
    }
}
