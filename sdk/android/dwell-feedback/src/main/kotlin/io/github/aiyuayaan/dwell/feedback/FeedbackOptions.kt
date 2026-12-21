package io.github.aiyuayaan.dwell.feedback

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.res.stringResource
import io.github.aiyuayaan.dwell.Dwell
import io.github.aiyuayaan.dwell.FeedbackKind

private const val LONGEST = 5000

/** Whether a field is there for the kinds that do not need it. */
public enum class Field { HIDDEN, OPTIONAL }

/**
 * What the dialog asks.
 *
 * @property kinds which are offered, in this order. A single one is not shown, because there is nothing to choose
 * @property kind the one selected at first
 * @property score for kinds other than a rating, which always needs one
 * @property message for a rating. The other kinds always need one
 */
@Immutable
public class FeedbackOptions(
    kinds: List<FeedbackKind> = listOf(FeedbackKind.PROBLEM, FeedbackKind.IDEA, FeedbackKind.RATING),
    kind: FeedbackKind? = null,
    public val score: Field = Field.HIDDEN,
    public val message: Field = Field.OPTIONAL,
) {
    public val kinds: List<FeedbackKind> = kinds.distinct().ifEmpty { listOf(FeedbackKind.OTHER) }
    public val kind: FeedbackKind = kind?.takeIf { it in this.kinds } ?: this.kinds[0]

    internal fun hasScore(kind: FeedbackKind) = kind == FeedbackKind.RATING || score == Field.OPTIONAL
    internal fun hasMessage(kind: FeedbackKind) = kind != FeedbackKind.RATING || message == Field.OPTIONAL
}

/** Every word of the dialog. Start from [defaults], which are string resources that an app can translate, and use `copy` for the rest. */
@Immutable
public data class FeedbackTexts(
    val title: String,
    val kinds: String,
    val problem: String,
    val idea: String,
    val rating: String,
    val other: String,
    val askProblem: String,
    val askIdea: String,
    val askRating: String,
    val askOther: String,
    val score: String,
    val scoreOptional: String,
    val scoreLow: String,
    val scoreHigh: String,
    /** With `%1$d` for the number. */
    val scoreOf: String,
    val personal: String,
    val needScore: String,
    val needMessage: String,
    /** With `%1$d` for the number. */
    val lettersLeft: String,
    /** With `%1$d` for the number. */
    val tooLong: String,
    val failed: String,
    val send: String,
    val close: String,
    val thanks: String,
    val onItsWay: String,
) {
    internal fun name(kind: FeedbackKind) = when (kind) {
        FeedbackKind.PROBLEM -> problem
        FeedbackKind.IDEA -> idea
        FeedbackKind.RATING -> rating
        FeedbackKind.OTHER -> other
    }

    internal fun ask(kind: FeedbackKind) = when (kind) {
        FeedbackKind.PROBLEM -> askProblem
        FeedbackKind.IDEA -> askIdea
        FeedbackKind.RATING -> askRating
        FeedbackKind.OTHER -> askOther
    }

    public companion object {
        @Composable public fun defaults(): FeedbackTexts = FeedbackTexts(
            title = stringResource(R.string.dwell_title),
            kinds = stringResource(R.string.dwell_kinds),
            problem = stringResource(R.string.dwell_problem),
            idea = stringResource(R.string.dwell_idea),
            rating = stringResource(R.string.dwell_rating),
            other = stringResource(R.string.dwell_other),
            askProblem = stringResource(R.string.dwell_ask_problem),
            askIdea = stringResource(R.string.dwell_ask_idea),
            askRating = stringResource(R.string.dwell_ask_rating),
            askOther = stringResource(R.string.dwell_ask_other),
            score = stringResource(R.string.dwell_score),
            scoreOptional = stringResource(R.string.dwell_score_optional),
            scoreLow = stringResource(R.string.dwell_score_low),
            scoreHigh = stringResource(R.string.dwell_score_high),
            scoreOf = stringResource(R.string.dwell_score_of),
            personal = stringResource(R.string.dwell_personal),
            needScore = stringResource(R.string.dwell_need_score),
            needMessage = stringResource(R.string.dwell_need_message),
            lettersLeft = stringResource(R.string.dwell_letters_left),
            tooLong = stringResource(R.string.dwell_too_long),
            failed = stringResource(R.string.dwell_failed),
            send = stringResource(R.string.dwell_send),
            close = stringResource(R.string.dwell_close),
            thanks = stringResource(R.string.dwell_thanks),
            onItsWay = stringResource(R.string.dwell_on_its_way),
        )
    }
}

internal enum class Missing { SCORE, MESSAGE, TOO_LONG }

/**
 * What somebody has filled in so far.
 *
 * @property kind null until one was chosen, then [FeedbackOptions.kind] counts
 * @property tried "Send" was pressed while something was missing, so the form says what
 * @property failed [Dwell] did not take it, for example because it was not started
 */
@Immutable
public data class FeedbackDraft(
    val kind: FeedbackKind? = null,
    val score: Int? = null,
    val message: String = "",
    val tried: Boolean = false,
    val failed: Boolean = false,
    val sent: Boolean = false,
) {
    internal fun kind(options: FeedbackOptions) = kind?.takeIf { it in options.kinds } ?: options.kind

    /** Below zero when it is too long. */
    internal val lettersLeft get() = LONGEST - message.codePointCount(0, message.length)

    internal fun missing(options: FeedbackOptions): Missing? {
        val kind = kind(options)
        return when {
            kind == FeedbackKind.RATING && score == null -> Missing.SCORE
            !options.hasMessage(kind) -> null
            kind != FeedbackKind.RATING && message.isBlank() -> Missing.MESSAGE
            lettersLeft < 0 -> Missing.TOO_LONG
            else -> null
        }
    }

    /** What to show after "Send": the thanks, or what is missing. Fields that the form does not show are not sent. */
    public fun send(options: FeedbackOptions = FeedbackOptions(), send: (FeedbackKind, Int?, String) -> Boolean = Dwell::feedback): FeedbackDraft {
        if (missing(options) != null) return copy(tried = true, failed = false)
        val kind = kind(options)
        val taken = send(kind, score.takeIf { options.hasScore(kind) }, if (options.hasMessage(kind)) message else "")
        return copy(tried = false, failed = !taken, sent = taken)
    }
}
