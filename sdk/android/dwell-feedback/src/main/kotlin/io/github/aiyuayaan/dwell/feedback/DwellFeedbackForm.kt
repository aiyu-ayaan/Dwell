package io.github.aiyuayaan.dwell.feedback

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.hideFromAccessibility
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.aiyuayaan.dwell.FeedbackKind

/** The letters that are left show from here on. */
private const val NEARLY_FULL = 500

/** With less height for all of it, the buttons scroll along. */
private val ROOM_FOR_BUTTONS = 280.dp

/** The field takes more than can be sent, so that a long text can be made shorter there. Without an end, Android would end the app when it saves the screen. */
private const val MOST_TYPED = 10_000

internal fun short(text: String) = if (text.length <= MOST_TYPED) text else text.take(MOST_TYPED).let { if (it.last().isHighSurrogate()) it.dropLast(1) else it }

/**
 * The form without a dialog around it and without a memory, for a sheet or a screen of your own. Keep the draft with [rememberFeedbackDraft].
 *
 * ```
 * var draft by rememberFeedbackDraft()
 * DwellFeedbackForm(draft, { draft = it }, onSend = { draft = draft.send() }, onClose = { … })
 * ```
 *
 * @param header in place of the title
 * @param footer below the fields
 * @param score in place of the row of five numbers. It is told the number and says which one was chosen
 */
@Composable
public fun DwellFeedbackForm(
    draft: FeedbackDraft,
    onDraftChange: (FeedbackDraft) -> Unit,
    onSend: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    options: FeedbackOptions = FeedbackOptions(),
    texts: FeedbackTexts = FeedbackTexts.defaults(),
    header: @Composable () -> Unit = { FeedbackHeader(texts) },
    footer: @Composable () -> Unit = {},
    score: @Composable (value: Int?, onChange: (Int?) -> Unit) -> Unit = { value, onChange -> FeedbackScore(value, onChange, texts) },
) {
    Form(anew(draft, onDraftChange), onDraftChange, onSend, onClose, modifier, options, texts, header, footer, score)
}

/** Whoever takes the form away without "Close" leaves the thanks or a complaint in the draft. Turning the phone may keep them. */
@Composable
internal fun anew(draft: FeedbackDraft, onDraftChange: (FeedbackDraft) -> Unit): FeedbackDraft {
    var shown by rememberSaveable { mutableStateOf(false) }
    val now = if (shown) draft else if (draft.sent) FeedbackDraft() else draft.copy(tried = false, failed = false)
    LaunchedEffect(Unit) {
        if (now != draft) onDraftChange(now)
        shown = true
    }
    return now
}

/** @param inside the space around everything. It scrolls along, because in a low window each line counts */
@Composable
internal fun Form(
    draft: FeedbackDraft,
    onDraftChange: (FeedbackDraft) -> Unit,
    onSend: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier,
    options: FeedbackOptions,
    texts: FeedbackTexts,
    header: @Composable () -> Unit,
    footer: @Composable () -> Unit,
    score: @Composable (value: Int?, onChange: (Int?) -> Unit) -> Unit,
    inside: Dp = 0.dp,
) = BoxWithConstraints(modifier, propagateMinConstraints = true) {
    // On its side with the keyboard open, a phone leaves room for two or three lines. Then all of it scrolls, the buttons too.
    val height = maxHeight
    val low = height - inside * 2 < ROOM_FOR_BUTTONS
    // Only modifiers change, so that the field stays the same one and keeps the keyboard.
    Column((if (low) Modifier.verticalScroll(rememberScrollState()) else Modifier).padding(inside)) {
        val middle = if (low) Modifier else Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())
        if (draft.sent) {
            Column(middle.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(8.dp)) {
                Text(texts.thanks, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
                Text(texts.onItsWay, style = MaterialTheme.typography.bodyLarge)
            }
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.End) { Action(texts.close, onClose, main = true) }
            return@Column
        }
        val kind = draft.kind(options)
        val missing = if (draft.tried) draft.missing(options) else null
        val message = remember { FocusRequester() }
        val view = remember { BringIntoViewRequester() }
        var writing by remember { mutableStateOf(false) }
        val line = with(LocalDensity.current) { Rect(0f, 0f, 1f, 64.dp.toPx()) }
        // The keyboard makes the window low only after the field has the focus, step by step.
        LaunchedEffect(height) { if (low && writing) view.bringIntoView(line) }
        var tries by remember { mutableIntStateOf(0) }
        LaunchedEffect(tries) { if (tries > 0 && missing != null && missing != Missing.SCORE) message.requestFocus() }

        // With enough room only this part scrolls, so a large font never pushes the buttons away.
        Column(middle, Arrangement.spacedBy(20.dp)) {
            header()
            if (options.kinds.size > 1) Kinds(options.kinds, kind, texts) { onDraftChange(draft.copy(kind = it, tried = false, failed = false)) }
            if (options.hasScore(kind)) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(if (kind == FeedbackKind.RATING) texts.score else texts.scoreOptional, style = MaterialTheme.typography.titleSmall)
                // One that is not needed can be taken back.
                score(draft.score) { onDraftChange(draft.copy(score = it.takeIf { kind == FeedbackKind.RATING || it != draft.score }, failed = false)) }
                if (missing == Missing.SCORE) Problem(texts.needScore)
            }
            if (options.hasMessage(kind)) Message(draft, kind, missing, texts, Modifier.focusRequester(message).onFocusChanged { writing = it.isFocused }.bringIntoViewRequester(view)) {
                onDraftChange(draft.copy(message = short(it).replace("\u0000", ""), failed = false))
            }
            footer()
            if (draft.failed) Problem(texts.failed)
        }
        FlowRow(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(8.dp, Alignment.End)) {
            Action(texts.close, onClose, main = false)
            Action(texts.send, { onSend(); tries++ }, main = true)
        }
    }
}

/** The title, for an own header around it. */
@Composable
public fun FeedbackHeader(texts: FeedbackTexts = FeedbackTexts.defaults()) {
    Text(texts.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
}

/** Five numbers in a row, with words for both ends. */
@Composable
public fun FeedbackScore(value: Int?, onChange: (Int?) -> Unit, texts: FeedbackTexts = FeedbackTexts.defaults()) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(Modifier.fillMaxWidth().selectableGroup(), Arrangement.spacedBy(4.dp)) {
            for (number in 1..5) {
                val chosen = number == value
                val name = texts.scoreOf.format(number)
                Surface(
                    selected = chosen,
                    onClick = { onChange(number) },
                    modifier = Modifier.weight(1f).heightIn(min = 48.dp).semantics { role = Role.RadioButton; contentDescription = name },
                    shape = MaterialTheme.shapes.small,
                    color = if (chosen) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surface,
                    border = BorderStroke(1.dp, if (chosen) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline),
                ) { Box(contentAlignment = Alignment.Center) { Text("$number", style = MaterialTheme.typography.titleMedium) } }
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
            End(texts.scoreLow, TextAlign.Start)
            End(texts.scoreHigh, TextAlign.End)
        }
    }
}

@Composable
private fun RowScope.End(text: String, side: TextAlign) =
    Text(text, Modifier.weight(1f), MaterialTheme.colorScheme.onSurfaceVariant, textAlign = side, style = MaterialTheme.typography.bodySmall)

@Composable
private fun Kinds(kinds: List<FeedbackKind>, chosen: FeedbackKind, texts: FeedbackTexts, onChoose: (FeedbackKind) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(texts.kinds, style = MaterialTheme.typography.titleSmall)
        FlowRow(Modifier.fillMaxWidth().selectableGroup(), Arrangement.spacedBy(8.dp)) {
            for (kind in kinds) FilterChip(
                selected = kind == chosen,
                onClick = { onChoose(kind) },
                label = { Text(texts.name(kind)) },
                // Only one can be chosen, so a screen reader must not call it a box to tick.
                modifier = Modifier.semantics { role = Role.RadioButton },
                leadingIcon = if (kind == chosen) { { Icon(painterResource(R.drawable.dwell_check), null, Modifier.size(18.dp)) } } else null,
                shape = MaterialTheme.shapes.small,
            )
        }
    }
}

@Composable
private fun Message(draft: FeedbackDraft, kind: FeedbackKind, missing: Missing?, texts: FeedbackTexts, modifier: Modifier, onChange: (String) -> Unit) {
    val left = draft.lettersLeft
    val focus = LocalFocusManager.current
    val problem = when {
        left < 0 -> texts.tooLong.format(-left)
        missing == Missing.MESSAGE && draft.message.isBlank() -> texts.needMessage
        else -> null
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // The field has the same name, and a screen reader would say it twice.
        Text(texts.ask(kind), Modifier.semantics { hideFromAccessibility() }, style = MaterialTheme.typography.titleSmall)
        OutlinedTextField(
            value = draft.message,
            onValueChange = onChange,
            modifier = modifier.fillMaxWidth().onPreviewKeyEvent {
                // A field of several lines would write a tab, and then a keyboard could never reach "Send".
                (it.key == Key.Tab && it.type == KeyEventType.KeyDown).also { tab -> if (tab) focus.moveFocus(if (it.isShiftPressed) FocusDirection.Previous else FocusDirection.Next) }
            }.semantics { contentDescription = texts.ask(kind); if (problem != null) error(problem) },
            supportingText = {
                Column(Modifier.semantics { if (problem != null) liveRegion = LiveRegionMode.Polite }) {
                    if (problem != null) Text(problem)
                    Text(texts.personal, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (left in 0..NEARLY_FULL) Text(texts.lettersLeft.format(left), color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            },
            isError = problem != null,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            minLines = 3,
            maxLines = 8,
            shape = MaterialTheme.shapes.small,
        )
    }
}

@Composable
private fun Problem(text: String) =
    Text(text, Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)

@Composable
private fun Action(text: String, onClick: () -> Unit, main: Boolean) {
    val modifier = Modifier.heightIn(min = 48.dp)
    if (main) Button(onClick, modifier, shape = MaterialTheme.shapes.small) { Text(text) }
    else TextButton(onClick, modifier, shape = MaterialTheme.shapes.small) { Text(text) }
}
