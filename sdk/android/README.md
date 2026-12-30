# Dwell for Android

MIT. Kotlin library that counts what people do in your app, reads remote controls, and sends feedback to a Dwell server that your company hosts.

**Nothing is recorded before `Dwell.setConsent(true)`.** Until somebody agrees, Overview and Reports stay empty for that person, and nothing is kept for later. Without `login` in the config, call `Dwell.identify` again after the consent if somebody is signed in, because before it did nothing. Controls and feedback work without consent.

```kotlin
// settings.gradle.kts of your app
dependencyResolutionManagement { repositories { google(); mavenCentral() } }

// build.gradle.kts of your app
dependencies {
    implementation("io.github.aiyu-ayaan:dwell:0.1.0-alpha.2")
    implementation("io.github.aiyu-ayaan:dwell-feedback:0.1.0-alpha.2")   // only for the ready dialog, needs Compose
}
```

| | `dwell` | `dwell-feedback` |
| --- | --- | --- |
| Lowest Android version | 7 (API 24), because WorkManager needs it | The same |
| `compileSdk` of your app | 35 or newer | 37 or newer, because Compose needs it |
| Brings along | WorkManager | Compose Material 3 |

R8 needs no rules of yours. [example/](example) is a complete app with everything on this page.

## Start

```kotlin
class MyApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Dwell.start(this, DwellConfig(url = "https://dwell.example.com", appKey = "app_..."))
    }
}
```

Or download `dwell-services.json` from the admin app, save it as `app/src/main/assets/dwell-services.json`, and write `Dwell.start(this)`. It takes `controls` and `login` too. A file in `app/src/debug/assets/` replaces it in debug builds, for example with the key of a test app. If the file is missing or broken nothing is sent, and `Dwell.status().problem` says why.

In the admin app you can accept **only your listed builds**. Then the library proves which build it is with [Key Attestation](https://developer.android.com/privacy-and-security/security-key-attestation): the phone's hardware signs the package name and signing certificate. Nothing goes to Google, and you do not write any code. Put your builds on the list (`./gradlew signingReport`; for Google Play take the **app signing** certificate from Play Console, not the upload key), or switch it on, let one build try and allow what appears. What is not accepted stays on the device and arrives after you allow it. Emulators and unlocked phones cannot prove anything, so use a second Dwell app with this switched off while you develop.

- Call it once, in `Application.onCreate`, on the main thread. It returns at once. It never throws and never waits for the network, so your app works the same when Dwell cannot be reached.
- `url` should be a domain that you own. It needs `https`. `http` works only for `localhost`, `127.0.0.1` and `10.0.2.2`, the computer that runs the emulator, and your app must allow it in its network security config.
- The app key is public. It can only send.
- The version comes from your package.
- Calls before `start` do nothing.
- **A Dwell in your own network:** an app with `targetSdk` 37 on Android 17 may reach local addresses, `10.0.2.2` included, only [with the permission `ACCESS_LOCAL_NETWORK`](https://developer.android.com/privacy-and-security/local-network-permission). Without it, requests end after a timeout. A Dwell on the internet needs no permission.

## Consent

```kotlin
Dwell.setConsent(analytics = true)                 // remembered on this device and sent to Dwell
Dwell.setConsent(analytics = false)                // stops, and deletes what still waits on the device
```

**Call it only when the person answers, not at each start.** When somebody said no on another device, the library stops recording here too, and `status().refusedElsewhere` is true. A `true` after that is a new yes, and it counts.

Your app asks the question and keeps the answer for its own screens. What was already sent stays on the server. A "no" is on the disk when the call returns: it creates one empty file, the only disk access on your thread. A later "yes" never brings back what waited before the "no".

## Events

```kotlin
Dwell.track("document_exported", mapOf("format" to "pdf", "pages" to 12))
```

- A name has 1 to 100 letters. The properties are at most 8 KB and 20 levels deep, with text, numbers, booleans, `null`, and maps and lists of them. An event with anything else, such as an enum or a `Date`, is not kept and counts as `invalid`: send its name or number instead.
- Never send names, email addresses or passwords.
- `track` gives the event its ID and time and returns. A thread of the library saves it a moment later, so a process that is killed in that same moment can lose its last events.
- The library itself sends `app_opened`, `app_active` (every 4 minutes while an activity is on the screen), `app_closed` and `events_dropped`. They make the number of visits and the typical time right. Turning the phone is not leaving the app.

**Update the Dwell server before the app.** A server without `/v1/consent` answers this library's choice about consent with an error. The choice goes first, so everything else waits until the server is updated.

## Sign-in and sign-out

Tell the library how to find out who is signed in, and call neither `identify` nor `reset`:

```kotlin
Dwell.start(this, DwellConfig(url, appKey, login = { fresh, answer ->
    val user = myAuth.user
    if (user == null) answer(DwellWho.Nobody)
    else user.token(fresh) { token -> answer(if (token == null) DwellWho.Unknown else DwellWho.Token(token)) }
}))

myAuth.onChange { Dwell.loginChanged() }   // without it, a change is noticed within 5 minutes of use
```

`ask` is called on a thread of the library and must call `answer` within 10 seconds. `Unknown` never signs anybody out. With Firebase Authentication:

```kotlin
val auth = FirebaseAuth.getInstance()
val login = DwellLogin { fresh, answer ->
    val user = auth.currentUser
    if (user == null) answer(DwellWho.Nobody)
    else user.getIdToken(fresh).addOnCompleteListener { task ->
        val token = if (task.isSuccessful) task.result.token else null
        answer(if (token == null) DwellWho.Unknown else DwellWho.Token(token))
    }
}
auth.addIdTokenListener(FirebaseAuth.IdTokenListener { Dwell.loginChanged() })
```

The server must know the login service: set it in the settings of the app. An anonymous Firebase user is linked like anybody else.

Without `login`:

```kotlin
Dwell.identify(token)   // after a sign-in, and at each start if you like
Dwell.reset()           // at sign-out
```

Your backend makes the token, see [the contract](../../contract/README.md#say-who-signed-in). The key that signs it never goes into the app. Without `reset`, two people who share a phone become one.

## Controls

```kotlin
val limit = Dwell.config.long("upload_limit_mb", default = 20)
```

A read never waits for the network. It gives the saved value, else the default of the call, else the one from the settings. A value of another type gives the default too. The library asks at the start and every 15 minutes while the app is in use.

| Read | Gives |
| --- | --- |
| `bool`, `text`, `double`, `long` | A value of that type. With no default anywhere: `false`, empty text or 0 |
| `json` | A `JSONObject`, `JSONArray`, text, number or boolean, or `null` |
| `all()` | Every value that counts now |
| `source(key)` | `SERVER`, `DEFAULT` or `NONE` |

Settings, all of them optional:

```kotlin
DwellConfig(
    url, appKey,
    ControlSettings(
        defaults = ControlSettings.fromJson(resources.openRawResource(R.raw.controls).reader().readText()),
        refreshSeconds = 900,
        timeoutSeconds = 10,
        apply = Apply.NEXT_START,
        details = mapOf("plan" to "pro"),
        debug = BuildConfig.DEBUG,
    ),
)
```

| Setting | Meaning | Starts as |
| --- | --- | --- |
| `defaults` | The values built into the app, in one place. The admin app exports them as a file, `fromJson` reads it | Empty |
| `refreshSeconds` | How often to ask while the app is in use. At least 60, or 10 with `debug` | 900 |
| `timeoutSeconds` | For one request, 1 to 30 | 10 |
| `apply` | `NEXT_START`: new values wait for the next start of the process or for `apply()`, so no screen changes while somebody uses it. `AT_ONCE`: they count as soon as they arrive | `NEXT_START` |
| `details` | What the app knows about itself, for lines in the admin app. Text, numbers and booleans, up to 100. Never stored on the server | Empty |
| `debug` | Allows a short `refreshSeconds` | `false` |

| Function | Does |
| --- | --- |
| `suspend refresh()` | Asks now, at most once in 10 seconds: `CHANGED`, `SAME`, `WAITING` or `FAILED` |
| `apply()` | New values count from now on. Says whether one changed |
| `onChange { keys -> }` | Told on the main thread when new values start to count. Close the result to stop |
| `info()` | Last answer, last problem, whether new values wait |
| `Dwell.setDetails(map)` | Replaces `details`, and asks again if something changed |

Android keeps processes for days, so with `NEXT_START` an app may want to call `apply()` at a quiet moment, for example on its start screen.

Values are public. Never put a secret there.

## Feedback

```kotlin
var open by rememberSaveable { mutableStateOf(false) }
if (open) DwellFeedbackDialog(onDismiss = { open = false })
```

The dialog looks like the rest of your app, because it uses your `MaterialTheme`. A text that is not sent stays when the phone is turned, and when the dialog is closed and opened again on the same screen. It works offline. The field takes 10,000 letters and says how many are too many: 5,000 can be sent.

| To change | Use |
| --- | --- |
| Kinds and their order | `options = FeedbackOptions(kinds = listOf(FeedbackKind.IDEA, FeedbackKind.PROBLEM))`. With one kind there is no choice to make, so it is not shown |
| The kind selected at first | `FeedbackOptions(kind = FeedbackKind.RATING)` |
| A score for all kinds | `FeedbackOptions(score = Field.OPTIONAL)`. A rating always needs one |
| No text for a rating | `FeedbackOptions(message = Field.HIDDEN)` |
| Words | `texts = FeedbackTexts.defaults().copy(title = "Tell us")` |
| Languages | Translate the strings that begin with `dwell_` in your own `res/values-de/strings.xml`. [Here they are](dwell-feedback/src/main/res/values/strings.xml) |
| Colours, letters, corners | Your `MaterialTheme`: `primary`, `secondaryContainer`, `surfaceContainerHigh`, and the shapes `small` and `extraLarge` |
| Width and more | `modifier` |
| Title, end and score | The slots `header`, `footer` and `score`. With a `header` of your own, set `title` in `texts` too: a screen reader says it when the dialog opens |
| What happens after | `onSent = { draft -> }` and `onClose = { sent -> }` |

```kotlin
DwellFeedbackDialog(
    onDismiss = close,
    options = FeedbackOptions(listOf(FeedbackKind.RATING)),
    footer = { Text("We read everything.") },
    score = { value, onChange -> MyStars(value, onChange) },
)
```

In a sheet or a screen of your own:

```kotlin
var draft by rememberFeedbackDraft()
DwellFeedbackForm(draft, { draft = it }, onSend = { draft = draft.send() }, onClose = close)
```

Do not put the form inside `Modifier.height(IntrinsicSize.…)` or `width(IntrinsicSize.…)`: it measures the room it has, and Compose stops the app there.

**Your own design.** `DwellFeedbackContainer` gives your composables the state and the actions, and draws nothing itself. It keeps what was filled in, checks it and sends it.

```kotlin
DwellFeedbackContainer(onClose = { open = false }) { form ->
    if (form.sent) MyThanks(form.close)
    else Column {
        MyKinds(form.kinds, form.kind, form::setKind)
        MyTextField(form.message, form::setMessage, error = form.needsMessage)
        MyButton("Send", form.send)
    }
}
```

With no Compose at all: `Dwell.feedback(FeedbackKind.PROBLEM, message = "The export stops")`. It says at once whether it is valid.

Never lead from a rating to a Google Play review.

After damage to the storage of the phone, the number of lost events is a minimum: what cannot be read cannot be counted.

## Status

`Dwell.status()` is for a debug screen: whether anything is recorded (`consent`, `refusedElsewhere`), whether a fresh token is wanted (`needsToken`), choices, links and feedback that wait (`messages`), events that wait, events that were lost and why, when Dwell last took something, the last problem in words, and whether the storage failed.

## When Dwell cannot be reached

Events wait on the device and are sent later. Each leaves the device only after a receipt from Dwell, and sending twice counts once. After 10 MB the oldest go, and Reports says how many. When the app leaves the front, WorkManager sends what is left as soon as there is a network, also after the process has ended.

## What is kept on the device

All of it is in the app's own `noBackupFilesDir`, which Android never backs up. Uninstalling the app deletes it.

| What | Where |
| --- | --- |
| Random IDs of the install, the visitor and the visit; the answer about consent; events, sign-in tokens and feedback that wait; the ID of the signed-in person | `dwell/queue.db` |
| The last controls | `dwell/controls.json` |
| "No" to usage data | `dwell/refused`, and `dwell/refused.before` for a moment after a later "yes" |

It is not encrypted by Dwell.

## Several processes

Dwell works in the main process of the app. In another one it reads the saved controls, `setConsent(false)` counts for the whole app, and all else does nothing. `status()` says so.

## Google Play's Data safety form

Read on 2026-12-22 against [Google's page about the form](https://support.google.com/googleplay/android-developer/answer/10787469). You are responsible for the answers, and they must cover the rest of your app too. This is not legal advice.

| Question | Answer for Dwell |
| --- | --- |
| Does your app collect or share any of the required user data types? | Yes. Data that leaves the device is collected, also when it goes to your own server and has only random IDs |
| Is all of the user data encrypted in transit? | Yes, for Dwell: it sends only with `https`, except to the own computer |
| Do you provide a way for users to request that their data is deleted? | **Depends on you.** The admin app can delete a person with everything about them. You need a place where people can ask for it |

| Data type | Collected | Shared | Required or optional | Purposes |
| --- | --- | --- | --- | --- |
| Device or other IDs: the random ID of the install | Yes | No, see below | Required, because the request for controls has it before any consent | App functionality, Analytics |
| App interactions: events | Yes | No | Optional, if your app really asks for consent | Analytics |
| With feedback a person sends: phone model, Android version and language. Declare them with the feedback | Yes | No | Optional, only when somebody sends feedback | App functionality |
| App activity: the choice about consent, sent to your Dwell with the random IDs | Yes | No | Required, because a no is sent too | App functionality |
| User IDs: the `sub` of the sign-in token | **Only with `login` or `identify`** | No | Optional, if your app really asks for consent | Analytics |
| Other user-generated content: feedback | **Only if you offer feedback** | No | Optional | App functionality, and Analytics if you evaluate it |
| Approximate location: country, region or city | **Depends on the setting in the admin app.** The server finds it from the address of the connection and drops the address. It is stored with events and with feedback. Choose no only if it is switched off | No | Optional, if your app really asks for consent | Analytics |
| Anything in your own events, properties, `details` or feedback | **Depends on you** | | | |

- **Processed ephemerally:** no for all of it, because Dwell stores it. `details` are used for one answer and never stored.
- **Shared:** Google does not count a transfer to a service provider that works for you, such as the company that runs your server. If anybody else gets the data, the answer is yes.

## Work on this library

```sh
./gradlew testDebugUnitTest lintDebug :example:assembleRelease
./gradlew :example:installDebug -Pdwell.url=http://10.0.2.2:18080 -Pdwell.key=app_...
```

- `sdk.dir` in `local.properties` or `ANDROID_HOME` must name the Android SDK.
- On a disk without links or permissions, for example NTFS, add `-Pdwell.build=$HOME/.cache/dwell-android`.
- The tests run every case of [contract/cases.json](../../contract/cases.json). They need Java 21 or newer, and download Android versions for Robolectric once.
- Address and key can also be given to an installed example: `adb shell am start -n io.github.aiyuayaan.dwell.example/.MainActivity --es url … --es key …`
