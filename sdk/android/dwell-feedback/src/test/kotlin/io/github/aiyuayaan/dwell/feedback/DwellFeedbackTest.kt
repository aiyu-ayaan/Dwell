package io.github.aiyuayaan.dwell.feedback

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.assertTouchHeightIsEqualTo
import androidx.compose.ui.test.assertTouchWidthIsEqualTo
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.dp
import io.github.aiyuayaan.dwell.FeedbackKind
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w360dp-h740dp")
class DwellFeedbackTest {
    @get:Rule val compose = createComposeRule()
    private var open by mutableStateOf(true)
    private val sent = ArrayList<Triple<FeedbackKind, Int?, String>>()
    private val told = ArrayList<String>()
    private var takes = true

    private fun show(options: FeedbackOptions = FeedbackOptions(), texts: (FeedbackTexts) -> FeedbackTexts = { it }) = compose.setContent {
        MaterialTheme {
            if (open) DwellFeedbackDialog(
                { open = false }, options = options, texts = texts(FeedbackTexts.defaults()), onSent = { told += "sent ${it.kind}" }, onClose = { told += "closed $it" },
                send = { kind, score, message -> takes.also { if (it) sent += Triple(kind, score, message) } },
            )
        }
    }

    private fun text(text: String) = compose.onNodeWithText(text)
    private fun field() = compose.onNode(hasSetTextAction())

    @Test fun a_form_of_the_apps_own_checks_sends_and_says_when_it_is_done() {
        lateinit var form: FeedbackForm
        compose.setContent {
            if (open) DwellFeedbackContainer({ open = false; told += "closed $it" }, send = { kind, score, message -> takes.also { if (it) sent += Triple(kind, score, message) } }) {
                form = it
                Text(if (it.sent) "Done" else if (it.needsMessage) "Write something" else it.message)
            }
        }
        compose.runOnIdle { form.send() }
        text("Write something").assertIsDisplayed()
        compose.runOnIdle { form.setKind(FeedbackKind.IDEA); form.setMessage("More colours"); form.send(); form.send() }
        text("Done").assertIsDisplayed()
        assertEquals(listOf(Triple(FeedbackKind.IDEA, null, "More colours")), sent)
        compose.runOnIdle { form.close() }
        assertEquals(listOf("closed true"), told)
    }

    @Test fun sends_a_problem_and_says_thank_you() {
        show()
        text("Problem").assertIsSelected()
        field().performTextInput("It crashed")
        text("Send").performClick()
        assertEquals(listOf(Triple(FeedbackKind.PROBLEM, null, "It crashed")), sent)
        text("Your feedback is on its way. Without a connection it is sent later.").assertIsDisplayed()
        text("Close").performClick()
        assertEquals(listOf("sent null", "closed true"), told)
        assertEquals(false, open)
        // The next one starts empty.
        open = true
        text("Send").performClick()
        text("Write a few words first.").assertIsDisplayed()
    }

    @Test fun says_what_is_missing() {
        show()
        text("Send").performClick()
        text("Write a few words first.").assertIsDisplayed()
        field().assertIsFocused().assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, "Write a few words first."))
        text("Rating").performClick()
        text("Send").performClick()
        text("Choose a number from 1 to 5.").assertIsDisplayed()
        compose.onNodeWithContentDescription("4 of 5").performClick()
        compose.onAllNodesWithText("Choose a number from 1 to 5.").assertCountEquals(0)
        text("Send").performClick()
        assertEquals(listOf(Triple(FeedbackKind.RATING, 4, "")), sent)
    }

    @Test fun kinds_and_their_order() {
        show(FeedbackOptions(listOf(FeedbackKind.OTHER, FeedbackKind.IDEA), kind = FeedbackKind.IDEA))
        val kinds = compose.onAllNodes(isSelectable())
        kinds.assertCountEquals(2)
        kinds[0].assertTextContains("Something else")
        kinds[1].assertTextContains("Idea").assertIsSelected()
        text("What would you like to see?").assertIsDisplayed()
    }

    @Test fun one_kind_is_not_a_choice() {
        show(FeedbackOptions(listOf(FeedbackKind.RATING), message = Field.HIDDEN))
        compose.onAllNodes(isSelectable()).assertCountEquals(5)
        compose.onAllNodes(hasSetTextAction()).assertCountEquals(0)
    }

    @Test fun an_optional_score_can_be_taken_back() {
        show(FeedbackOptions(score = Field.OPTIONAL))
        val two = compose.onNodeWithContentDescription("2 of 5")
        two.performClick().assertIsSelected()
        field().performScrollTo().performTextInput("x")
        text("Send").performClick()
        text("Close").performClick()
        open = true
        two.performClick()
        two.performClick()
        field().performScrollTo().performTextInput("y")
        text("Send").performClick()
        assertEquals(listOf(2, null), sent.map { it.second })
    }

    @Test fun fields_that_are_not_shown_are_not_sent() {
        show(FeedbackOptions(listOf(FeedbackKind.RATING, FeedbackKind.IDEA), message = Field.HIDDEN))
        compose.onNodeWithContentDescription("5 of 5").performClick()
        text("Idea").performClick()
        field().performTextInput("Darker")
        text("Rating").performClick()
        text("Send").performClick()
        text("Close").performClick()
        open = true
        text("Idea").performClick()
        field().performTextInput("Darker")
        text("Send").performClick()
        assertEquals(listOf(Triple(FeedbackKind.RATING, 5, ""), Triple(FeedbackKind.IDEA, null, "Darker")), sent)
    }

    @Test fun letters_left() {
        show()
        field().performTextReplacement("x".repeat(4499))
        compose.onAllNodesWithText("Letters left:", substring = true).assertCountEquals(0)
        field().performTextReplacement("😀".repeat(4500))
        text("Letters left: 500").assertExists()
        field().performTextReplacement("x".repeat(5012))
        text("Too long. Letters to remove: 12").assertExists()
        text("Send").performClick()
        assertEquals(0, sent.size)
    }

    @Test fun a_pasted_book_is_cut() {
        show()
        field().performTextReplacement("x" + "😀".repeat(300_000))
        // 1 letter and 4,999 pictures of two characters each: the half of a picture does not stay.
        text("Letters left: 0").assertExists()
        field().performTextReplacement("x".repeat(600_000))
        text("Too long. Letters to remove: 5000").assertExists()
    }

    @Test fun a_closed_dialog_keeps_the_text() {
        show()
        field().performTextInput("Half a sent")
        text("Close").performClick()
        assertEquals(listOf("closed false"), told)
        open = true
        field().assertTextContains("Half a sent")
    }

    @Test fun a_dialog_that_opens_again_does_not_complain() {
        show()
        text("Send").performClick()
        text("Close").performClick()
        open = true
        text("Send").assertIsDisplayed()
        compose.onAllNodesWithText("Write a few words first.").assertCountEquals(0)
    }

    @Test fun a_form_that_is_shown_again_after_the_thanks_starts_anew() {
        val thanks = "Your feedback is on its way. Without a connection it is sent later."
        var inDialog by mutableStateOf(false)
        compose.setContent {
            MaterialTheme {
                var draft by rememberFeedbackDraft()
                if (open && inDialog) DwellFeedbackDialog({ open = false }, send = { _, _, _ -> true })
                else if (open) DwellFeedbackForm(draft, { draft = it }, onSend = { draft = draft.send { _, _, _ -> true } }, onClose = {})
            }
        }
        for (next in listOf(false, true, false)) {
            field().performTextInput("x")
            text("Send").performClick()
            text(thanks).assertIsDisplayed()
            // The host takes it away without "Close".
            open = false
            compose.waitForIdle()
            inDialog = next
            open = true
            compose.onAllNodesWithText(thanks).assertCountEquals(0)
            text("Problem").assertIsSelected()
        }
    }

    @Test fun turning_the_phone_keeps_the_thanks() {
        val turning = StateRestorationTester(compose)
        turning.setContent {
            MaterialTheme {
                var draft by rememberFeedbackDraft()
                DwellFeedbackForm(draft, { draft = it }, onSend = { draft = draft.send { _, _, _ -> true } }, onClose = {})
            }
        }
        field().performTextInput("x")
        text("Send").performClick()
        turning.emulateSavedInstanceStateRestore()
        text("Thank you").assertIsDisplayed()
    }

    @OptIn(ExperimentalTestApi::class)
    @Test fun tab_leaves_the_field() {
        show()
        field().performTextInput("x")
        field().performKeyInput { pressKey(Key.Tab) }
        text("Close").assertIsFocused().performKeyInput { pressKey(Key.Tab) }
        text("Send").assertIsFocused().performKeyInput { repeat(2) { withKeyDown(Key.ShiftLeft) { pressKey(Key.Tab) } } }
        field().assertIsFocused().assertTextContains("x").performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(Key.Tab) } }
        text("Rating").assertIsFocused()
    }

    @Test fun says_when_dwell_does_not_take_it() {
        takes = false
        show()
        field().performTextInput("x")
        text("Send").performClick()
        text("Feedback cannot be sent right now. Your text is still here.").performScrollTo().assertIsDisplayed()
        field().assertTextContains("x")
    }

    @Test fun every_text_can_be_changed() {
        show { it.copy(title = "Rückmeldung", problem = "Fehler", send = "Senden", askProblem = "Was ging schief?", personal = "Keine Namen.") }
        for (word in listOf("Rückmeldung", "Fehler", "Senden", "Was ging schief?", "Keine Namen.")) compose.onAllNodesWithText(word)[0].assertExists()
    }

    @Test fun slots() {
        compose.setContent {
            MaterialTheme {
                DwellFeedbackDialog(
                    {}, options = FeedbackOptions(listOf(FeedbackKind.RATING)), header = { Text("My header") }, footer = { Text("My footer") },
                    score = { value, onChange -> TextButton({ onChange(3) }) { Text("Three ${value ?: "?"}") } }, send = { kind, score, message -> sent += Triple(kind, score, message); true },
                )
            }
        }
        text("My header").assertIsDisplayed()
        text("My footer").assertExists()
        text("Three ?").performClick()
        text("Three 3").assertIsDisplayed()
        text("Send").performClick()
        assertEquals(3, sent.single().second)
    }

    @Test fun targets_and_roles() {
        show(FeedbackOptions(kind = FeedbackKind.RATING))
        for (kind in listOf("Problem", "Idea", "Rating")) text(kind).assertTouchHeightIsEqualTo(48.dp).assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton))
        for (n in 1..5) compose.onNodeWithContentDescription("$n of 5").assertHeightIsAtLeast(48.dp).assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton))
        for (button in listOf("Close", "Send")) text(button).assertHeightIsAtLeast(48.dp)
    }

    @Test @Config(qualifiers = "w740dp-h130dp") fun in_a_low_window_everything_scrolls() {
        show()
        text("Send feedback").assertIsDisplayed()
        field().performScrollTo().assertIsDisplayed().performTextInput("x")
        text("Send").performScrollTo().assertIsDisplayed().assertHeightIsAtLeast(48.dp).performClick()
        assertEquals(1, sent.size)
        text("Thank you").assertIsDisplayed()
        text("Close").performScrollTo().performClick()
        assertEquals(false, open)
    }

    @Test @Config(qualifiers = "w320dp-h400dp", fontScale = 2f) fun a_large_font_on_a_small_screen_leaves_the_buttons() {
        show(FeedbackOptions(FeedbackKind.entries, score = Field.OPTIONAL))
        text("Send").assertIsDisplayed()
        field().performScrollTo().assertIsDisplayed()
        text("Something else").performScrollTo().assertIsDisplayed()
    }

    @Test fun a_long_text_set_by_the_app_is_saved_short() {
        assertEquals(10_000, (listOf(FeedbackDraft(message = "x".repeat(600_000)))[2] as String).length)
    }
}
