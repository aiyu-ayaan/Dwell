package io.github.aiyuayaan.dwell.example

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.aiyuayaan.dwell.Dwell
import io.github.aiyuayaan.dwell.FeedbackKind
import io.github.aiyuayaan.dwell.feedback.DwellFeedbackDialog
import io.github.aiyuayaan.dwell.feedback.DwellFeedbackForm
import io.github.aiyuayaan.dwell.feedback.FeedbackOptions
import io.github.aiyuayaan.dwell.feedback.FeedbackTexts
import io.github.aiyuayaan.dwell.feedback.Field
import io.github.aiyuayaan.dwell.feedback.rememberFeedbackDraft
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.text.DateFormat
import java.util.Date

class MainActivity : ComponentActivity() {
    private val app get() = application as ExampleApp

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        app.take(intent)
        enableEdgeToEdge()
        setContent { ExampleTheme { Surface(color = MaterialTheme.colorScheme.background) { Screen(app) } } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        app.take(intent)
    }
}

@Composable
private fun Screen(app: ExampleApp) {
    var agreed by remember { mutableStateOf(app.agreed) }
    val answer = { yes: Boolean ->
        agreed = yes
        app.agreed = yes
        Dwell.setConsent(yes)
        // Without consent `identify` did nothing, so somebody who is signed in already is linked now.
        if (yes && app.token.isNotEmpty()) Dwell.identify(app.token)
    }
    Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(20.dp).widthIn(max = 640.dp), Arrangement.spacedBy(28.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Dwell example", Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineMedium)
            Note(if (app.key.isEmpty()) "No app key yet. See the README for how to give one." else "Sends to ${app.url}")
        }
        Consent(agreed, answer)
        Events(agreed == true)
        SignIn(app)
        Controls(app)
        Feedback()
        Status()
    }
    if (agreed == null) Ask(answer)
}

/** Step 2: ask once at the first start. Yes and no are equally easy, and closing it is not a yes. */
@Composable
private fun Ask(answer: (Boolean) -> Unit) = AlertDialog(
    onDismissRequest = { answer(false) },
    title = { Text("May we see how the app is used?") },
    text = { Text("It shows us which parts help and which do not. We never see what you write or who you are. You can change this at any time.") },
    confirmButton = { TextButton({ answer(true) }, shape = MaterialTheme.shapes.small) { Text("Yes, that is fine") } },
    dismissButton = { TextButton({ answer(false) }, shape = MaterialTheme.shapes.small) { Text("No, thank you") } },
    shape = MaterialTheme.shapes.large,
)

/** The changed mind: the same question for as long as the app exists. "No" also deletes what still waits on the device. */
@Composable
private fun Consent(agreed: Boolean?, answer: (Boolean) -> Unit) = Part("Usage data", "Until you agree, nothing is recorded.") {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(agreed == true, role = Role.Switch, onValueChange = answer),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        Text("Share how I use the app", Modifier.weight(1f))
        Switch(agreed == true, null)
    }
}

/** Step 3: what people do. */
@Composable
private fun Events(agreed: Boolean) = Part("What people do", if (agreed) "Each button records an event." else "You did not agree, so these buttons record nothing.") {
    var pages by rememberSaveable { mutableIntStateOf(1) }
    Buttons {
        Choice("Export a document") { Dwell.track("document_exported", mapOf("format" to "pdf", "pages" to pages++)) }
        Choice("Open the help") { Dwell.track("help_opened") }
        Choice("Record 100 at once") { repeat(100) { Dwell.track("list_scrolled", mapOf("row" to it)) } }
    }
}

/** Steps 4 and 5: sign-in and sign-out. */
@Composable
private fun SignIn(app: ExampleApp) = Part("Sign-in", "Your backend signs a token for the person. Paste one here to try it.") {
    var token by rememberSaveable { mutableStateOf(app.token) }
    var signedIn by remember { mutableStateOf(app.token.isNotEmpty()) }
    OutlinedTextField(token, { token = it }, Modifier.fillMaxWidth(), label = { Text("Token") }, enabled = !signedIn, singleLine = true, shape = MaterialTheme.shapes.small)
    Buttons {
        if (signedIn) Choice("Sign out") {
            app.token = ""
            token = ""
            signedIn = false
            // The next person on this phone is somebody else.
            Dwell.reset()
        } else Choice("Sign in") {
            app.token = token.trim()
            signedIn = token.isNotBlank()
            Dwell.identify(token.trim())
        }
    }
}

/** Step 6: controls. Their settings are in [ExampleApp]. */
@Composable
private fun Controls(app: ExampleApp) = Part("Controls", "Change them in the admin app. New values count from the next start, or when you use them here.") {
    val scope = rememberCoroutineScope()
    var changes by remember { mutableIntStateOf(0) }
    var said by rememberSaveable { mutableStateOf("") }
    var plan by remember { mutableStateOf(app.plan) }
    DisposableEffect(Unit) {
        val listening = Dwell.config.onChange { keys -> changes++; said = "Changed: ${keys.sorted().joinToString()}" }
        onDispose { listening.close() }
    }
    remember(changes) {
        // A read with its default, as an app uses it.
        val limit = Dwell.config.long("upload_limit_mb", default = 20)
        listOf("Files up to $limit MB can be uploaded.") + Dwell.config.all().map { (key, value) -> "$key: $value (${Dwell.config.source(key).name.lowercase()})" }
    }.forEach { Text(it) }
    Buttons {
        Choice("Ask now") { scope.launch { said = "Asked: ${Dwell.config.refresh().name.lowercase()}" } }
        Choice("Use new values") { if (!Dwell.config.apply()) said = "Nothing new" }
        Choice("Plan: $plan") {
            plan = if (plan == "free") "pro" else "free"
            app.plan = plan
            Dwell.setDetails(mapOf("plan" to plan))
        }
    }
    val info by every(1000) { Dwell.config.info() }
    Note(listOfNotNull(said.ifEmpty { null }, "Last answer: ${time(info.lastAnswer)}", if (info.newValuesWait) "New values wait." else null, info.problem).joinToString("\n"))
}

/** Step 7: the ready dialog, and how far it can change. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Feedback() = Part("Feedback", "Works offline and without agreeing to usage data.") {
    var open by rememberSaveable { mutableStateOf("") }
    val close = { open = "" }
    Buttons {
        for (look in listOf("As it comes", "Everything", "Only a rating", "In a sheet")) Choice(look) { open = look }
    }
    when (open) {
        "As it comes" -> DwellFeedbackDialog(close)
        "Everything" -> DwellFeedbackDialog(
            close,
            options = FeedbackOptions(FeedbackKind.entries, kind = FeedbackKind.IDEA, score = Field.OPTIONAL),
            texts = FeedbackTexts.defaults().copy(title = "Tell the makers", send = "Send to the makers"),
            footer = { Note("We read everything and answer in the next version.") },
        )
        "Only a rating" -> DwellFeedbackDialog(
            close,
            options = FeedbackOptions(listOf(FeedbackKind.RATING), message = Field.HIDDEN),
            // Also what a screen reader says when the dialog opens. A header of your own would need the same title here.
            texts = FeedbackTexts.defaults().copy(title = "One question"),
            score = { value, onChange -> Buttons { listOf("Bad" to 1, "Fine" to 3, "Good" to 5).forEach { (name, score) -> Choice(name, value == score) { onChange(score) } } } },
        )
        "In a sheet" -> ModalBottomSheet(close, containerColor = MaterialTheme.colorScheme.surface) {
            var draft by rememberFeedbackDraft()
            DwellFeedbackForm(draft, { draft = it }, onSend = { draft = draft.send() }, onClose = close, Modifier.padding(horizontal = 24.dp).padding(bottom = 16.dp))
        }
    }
}

/** Step 8: for a debug screen. */
@Composable
private fun Status() = Part("Status", "What the library says about itself.") {
    val status by every(500) { Dwell.status() }
    Text("Waiting: ${status.waiting}")
    Text("Last sent: ${time(status.lastSent)}")
    Text("Dropped: ${status.dropped.full} full, ${status.dropped.refused} refused, ${status.dropped.invalid} invalid")
    status.problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    if (status.inMemory) Text("The storage cannot be used.", color = MaterialTheme.colorScheme.error)
    Buttons { Choice("Send now") { Dwell.flush() } }
}

@Composable
private fun <T> every(ms: Long, read: () -> T) = remember { mutableStateOf(read()) }.also { LaunchedEffect(Unit) { while (true) { it.value = read(); delay(ms) } } }

private fun time(at: Long?) = at?.let { DateFormat.getTimeInstance().format(Date(it)) } ?: "never"

@Composable
private fun Part(title: String, note: String, content: @Composable ColumnScope.() -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
    HorizontalDivider(Modifier.padding(bottom = 12.dp))
    Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
    Note(note)
    content()
}

@Composable
private fun Note(text: String) = Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)

@Composable
private fun Buttons(content: @Composable () -> Unit) = FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }

@Composable
private fun Choice(name: String, chosen: Boolean = false, onClick: () -> Unit) {
    if (chosen) Button(onClick, Modifier.heightIn(min = 48.dp), shape = MaterialTheme.shapes.small) { Text(name) }
    else OutlinedButton(onClick, Modifier.heightIn(min = 48.dp), shape = MaterialTheme.shapes.small) { Text(name) }
}
