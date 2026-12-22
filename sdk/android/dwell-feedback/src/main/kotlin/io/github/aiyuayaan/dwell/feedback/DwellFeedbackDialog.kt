package io.github.aiyuayaan.dwell.feedback

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.aiyuayaan.dwell.Dwell
import io.github.aiyuayaan.dwell.FeedbackKind

/**
 * Asks for feedback and sends it with [Dwell.feedback], also offline and without consent for usage data. Its look is the app's [MaterialTheme].
 *
 * A text that is not sent stays when the phone is turned and when the dialog is closed and opened again on the same screen.
 *
 * ```
 * if (open) DwellFeedbackDialog(onDismiss = { open = false })
 * ```
 *
 * @param onDismiss take the dialog away
 * @param modifier for the panel, for example its width
 * @param header in place of the title. Give its words as `title` in [texts] too: a screen reader says that when the dialog opens
 * @param footer below the fields
 * @param score in place of the row of five numbers. It is told the number and says which one was chosen
 * @param onSent told what was sent, before the thanks show
 * @param onClose told whether something was sent, before [onDismiss]
 * @param send in place of [Dwell.feedback]. Gives whether it was taken
 */
@Composable
public fun DwellFeedbackDialog(
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    options: FeedbackOptions = FeedbackOptions(),
    texts: FeedbackTexts = FeedbackTexts.defaults(),
    header: @Composable () -> Unit = { FeedbackHeader(texts) },
    footer: @Composable () -> Unit = {},
    score: @Composable (value: Int?, onChange: (Int?) -> Unit) -> Unit = { value, onChange -> FeedbackScore(value, onChange, texts) },
    onSent: (FeedbackDraft) -> Unit = {},
    onClose: (sent: Boolean) -> Unit = {},
    send: (FeedbackKind, Int?, String) -> Boolean = Dwell::feedback,
) {
    var draft by rememberFeedbackDraft()
    val close = {
        val sent = draft.sent
        // The text stays, but a dialog that opens again begins without complaints.
        draft = if (sent) FeedbackDraft() else draft.copy(tried = false, failed = false)
        onClose(sent)
        onDismiss()
    }
    // The window fills the screen, so that the keyboard makes the panel smaller and does not cover it.
    Dialog(close, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Box(Modifier.fillMaxSize().safeDrawingPadding().padding(16.dp, 8.dp), Alignment.Center) {
            Surface(
                modifier.widthIn(max = 480.dp).fillMaxWidth().semantics { paneTitle = texts.title },
                MaterialTheme.shapes.extraLarge, MaterialTheme.colorScheme.surfaceContainerHigh,
            ) {
                Form(
                    anew(draft) { draft = it }, { draft = it },
                    onSend = {
                        draft = draft.send(options, send)
                        if (draft.sent) onSent(draft)
                    },
                    onClose = close, Modifier, options, texts, header, footer, score, inside = 24.dp,
                )
            }
        }
    }
}

/** What was filled in so far. It lives as long as the screen, also while the form is closed, and outlives turning the phone and the end of the process. */
@Composable
public fun rememberFeedbackDraft(): MutableState<FeedbackDraft> =
    if (LocalViewModelStoreOwner.current == null) rememberSaveable(stateSaver = saver) { mutableStateOf(FeedbackDraft()) }
    else viewModel(key = "dwell-feedback") { Kept(createSavedStateHandle()) }

private class Kept(private val saved: SavedStateHandle) : ViewModel(), MutableState<FeedbackDraft> {
    private var draft by mutableStateOf(saved.get<ArrayList<Any?>>("draft")?.let(::draftOf) ?: FeedbackDraft())
    override var value: FeedbackDraft
        get() = draft
        set(new) { draft = new; saved["draft"] = listOf(new) }
    override fun component1(): FeedbackDraft = value
    override fun component2(): (FeedbackDraft) -> Unit = { value = it }
}

/** Plain values and no class of ours, because an update of the app may have other names. */
// An app can set the draft itself. Android ends an app whose saved state is large.
internal fun listOf(draft: FeedbackDraft): ArrayList<Any?> = arrayListOf(draft.kind?.name, draft.score, short(draft.message), draft.sent)

private fun draftOf(list: List<Any?>) =
    FeedbackDraft(FeedbackKind.entries.find { it.name == list[0] }, list[1] as Int?, list[2] as String, sent = list[3] as Boolean)

private val saver = listSaver<FeedbackDraft, Any?>({ listOf(it) }, ::draftOf)
