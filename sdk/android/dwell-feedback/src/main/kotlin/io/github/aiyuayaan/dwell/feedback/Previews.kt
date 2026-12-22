package io.github.aiyuayaan.dwell.feedback

import android.content.res.Configuration
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import io.github.aiyuayaan.dwell.FeedbackKind

@Preview(name = "Light", widthDp = 360)
@Preview(name = "Dark", widthDp = 360, uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "Large font", widthDp = 360, fontScale = 2f)
private annotation class Looks

@Composable
private fun Show(draft: FeedbackDraft, options: FeedbackOptions = FeedbackOptions()) {
    val ink = Color(0xFF15161A)
    val paper = Color(0xFFF4F4F2)
    val colors = if (isSystemInDarkTheme()) darkColorScheme(primary = paper, onPrimary = ink, secondaryContainer = Color(0xFF34363E), surface = ink)
    else lightColorScheme(primary = ink, secondaryContainer = Color(0xFFE1E4EA), surface = Color.White)
    MaterialTheme(colors) { Surface {
        val texts = FeedbackTexts.defaults()
        Form(draft, {}, {}, {}, Modifier.padding(24.dp), options, texts, { FeedbackHeader(texts) }, {}, { value, onChange -> FeedbackScore(value, onChange, texts) })
    } }
}

@Looks @Composable private fun Empty() = Show(FeedbackDraft())
@Looks @Composable private fun Rating() = Show(FeedbackDraft(FeedbackKind.RATING, 4))
@Preview(widthDp = 360) @Composable private fun SomethingIsMissing() = Show(FeedbackDraft(FeedbackKind.RATING, tried = true))
@Preview(widthDp = 360) @Composable private fun NoText() = Show(FeedbackDraft(tried = true), FeedbackOptions(listOf(FeedbackKind.PROBLEM)))
@Preview(widthDp = 360) @Composable private fun NearlyFull() = Show(FeedbackDraft(message = "x".repeat(4900)))
@Preview(widthDp = 360) @Composable private fun Sent() = Show(FeedbackDraft(sent = true))
