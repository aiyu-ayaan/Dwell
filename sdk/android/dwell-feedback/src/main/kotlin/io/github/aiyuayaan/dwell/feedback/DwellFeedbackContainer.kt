package io.github.aiyuayaan.dwell.feedback

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import io.github.aiyuayaan.dwell.Dwell
import io.github.aiyuayaan.dwell.FeedbackKind

/**
 * What a form of your own shows and does. [DwellFeedbackContainer] gives it.
 *
 * @property kinds which can be chosen
 * @property kind the one that is chosen
 * @property lettersLeft below zero when the text is too long
 * @property hasScore whether this kind asks for a number from 1 to 5, and [hasMessage] for a text
 * @property needsScore "Send" was pressed and the number is missing. The same for [needsMessage] and [tooLong]
 * @property failed it was not taken, for example because Dwell was not started
 * @property sent it is on its way, so say thank you
 */
public class FeedbackForm internal constructor(
    draft: FeedbackDraft,
    options: FeedbackOptions,
    private val change: ((FeedbackDraft) -> FeedbackDraft) -> Unit,
    /** Checks what is filled in and sends it. */
    public val send: () -> Unit,
    /** Ends the form. What was not sent is there again the next time. */
    public val close: () -> Unit,
) {
    public val kinds: List<FeedbackKind> = options.kinds
    public val kind: FeedbackKind = draft.kind(options)
    public val score: Int? = draft.score
    public val message: String = draft.message
    public val lettersLeft: Int = draft.lettersLeft
    public val hasScore: Boolean = options.hasScore(kind)
    public val hasMessage: Boolean = options.hasMessage(kind)
    private val missing = if (draft.tried) draft.missing(options) else null
    public val needsScore: Boolean = missing == Missing.SCORE
    public val needsMessage: Boolean = missing == Missing.MESSAGE && message.isBlank()
    public val tooLong: Boolean = lettersLeft < 0
    public val failed: Boolean = draft.failed
    public val sent: Boolean = draft.sent

    public fun setKind(kind: FeedbackKind) { if (kind in kinds) change { it.copy(kind = kind, tried = false, failed = false) } }
    public fun setScore(score: Int?) { change { it.copy(score = score?.coerceIn(1, 5), failed = false) } }
    public fun setMessage(message: String) { change { it.copy(message = short(message).replace("\u0000", ""), failed = false) } }
}

/**
 * A feedback form that you draw yourself, with your own theme and parts. This keeps what was filled in, checks it, and sends it, also offline.
 * Put it where you like: a screen, your own dialog or a sheet.
 *
 * ```
 * DwellFeedbackContainer(onClose = { open = false }) { form ->
 *     if (form.sent) Text("Thank you")
 *     else {
 *         MyTextField(form.message, form::setMessage, error = form.needsMessage)
 *         MyButton("Send", form.send)
 *     }
 * }
 * ```
 *
 * @param onClose told whether something was sent
 * @param onSent told what was sent
 * @param send in place of [Dwell.feedback]. Gives whether it was taken
 */
@Composable
public fun DwellFeedbackContainer(
    onClose: (sent: Boolean) -> Unit,
    options: FeedbackOptions = FeedbackOptions(),
    onSent: (FeedbackDraft) -> Unit = {},
    send: (FeedbackKind, Int?, String) -> Boolean = Dwell::feedback,
    content: @Composable (form: FeedbackForm) -> Unit,
) {
    var draft by rememberFeedbackDraft()
    val shown = anew(draft) { draft = it }
    content(
        FeedbackForm(
            shown, options, { edit -> draft = edit(draft) },
            send = {
                // Twice pressed must not send twice.
                if (!draft.sent) {
                    val next = draft.send(options, send)
                    draft = next
                    if (next.sent) onSent(next)
                }
            },
            close = {
                val sent = draft.sent
                draft = if (sent) FeedbackDraft() else draft.copy(tried = false, failed = false)
                onClose(sent)
            },
        ),
    )
}
