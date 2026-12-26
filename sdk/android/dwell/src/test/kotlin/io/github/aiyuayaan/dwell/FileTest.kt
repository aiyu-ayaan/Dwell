package io.github.aiyuayaan.dwell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** dwell-services.json, see contract/README.md. */
@RunWith(RobolectricTestRunner::class)
class FileTest {
    @Test fun theFileIsReadAndABrokenOneIsNotUsed() {
        val read = fromFile("""{"app":"A","url":"https://d.example","appKey":"app_1","later":2}""", ControlSettings(), null)!!
        assertEquals("https://d.example" to "app_1", read.url to read.appKey)
        for (broken in listOf("", "[]", """{"url":"https://d.example"}""")) assertNull(fromFile(broken, ControlSettings(), null))
    }
}
