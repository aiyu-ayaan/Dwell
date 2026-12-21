# Notifications

Status: proposed. Nothing is built. Sources were read on 2026-12-21. Points and numbers without a link are design choices to test.

## Two ways to reach a person

| | Push | Inbox |
| --- | --- | --- |
| Platforms | Android | Web, desktop, and Android as a fallback |
| Works when the app is closed | Yes | No. It is shown when the person is next active |
| Carried by | Firebase Cloud Messaging (FCM) | Dwell itself |
| Permission | Asked on Android 13 and later | None for a message inside the app |

One **campaign** can use both. The team writes it once, chooses who gets it, and Dwell decides the way for each person.

Browser push for closed websites is not in this plan. It could be added later.

## A campaign

- **Text:** title, body, picture, up to two buttons, and the screen or address to open. Different text per language.
- **Kind:** promotion, or service message such as "your export is ready".
- **Who:** the same rules as remote config, plus behaviour, for example "opened the app 5 times, never exported".
- **When:** now, at a time, at that time in each person's time zone, or after an event.
- **End:** when it is no longer useful. Every campaign needs one.
- **Goal:** an event that means success, for example `purchase_completed` within 24 hours.

Before sending, the team sees how many people match, how many can be reached and why the others cannot, and can send a test to their own device.

## Android with FCM

```text
 Admin app ─► campaign ─► Dwell picks people ─► sender ─► FCM ─► phone
                                                  ▲                │
                          failed address removed ─┘                ▼
                                                          Dwell Android SDK
                                                    shows it, records the result
                                                                   │
                 reports ◄── events, also after being offline ◄────┘
```

### Setup

1. The app uses the company's own Firebase project.
2. The company creates a service account that may only send messages, and uploads its key to Dwell. It is encrypted like every other credential.
3. The app adds a second library, `dwell-push`. Apps without push do not carry Firebase.

```kotlin
Dwell.push.enable()                     // registers with FCM
Dwell.push.askPermission(activity)      // the app chooses the moment
Dwell.setConsent(promotions = true)     // separate from the Android permission
```

An app that already receives FCM messages keeps its own service and passes messages on:

```kotlin
override fun onMessageReceived(message: RemoteMessage) {
    if (Dwell.push.handle(message)) return
    // the app's own messages
}
```

### The device address

Google is replacing registration tokens with **Firebase Installation IDs**. All token calls are deprecated, and both work during the change ([Firebase](https://firebase.google.com/docs/cloud-messaging/migrate/tokens-to-fids)). Dwell starts with the new IDs only.

- The SDK sends the ID to Dwell when it registers, and again once a week. Google recommends such a refresh.
- Dwell stores the ID with the install, the date, and whether notifications are allowed.
- An `UNREGISTERED` answer removes the address. Google treats a device as inactive after a month without contact, and Android registrations expire after 270 days ([Firebase](https://firebase.google.com/docs/cloud-messaging/manage-tokens)).
- At sign-out the link to the user ends at once, so the next person on that phone does not get the last person's messages.

### Who draws the notification

| | FCM draws it | Dwell's SDK draws it |
| --- | --- | --- |
| App in the background | FCM shows it without starting app code | SDK gets the data and shows it |
| Dwell knows it was shown | No | Yes |
| Dwell knows it was swiped away | No | Yes |

**Choice: the SDK draws it,** from a data message, because tracking was asked for. It must finish within about 10 seconds ([Firebase](https://firebase.google.com/docs/cloud-messaging/android/receive-messages)). If the picture is slow, it shows the text alone.

Google has a new message format, `AndroidConfigV2`, made for this. The app may change the notification, and FCM shows a fallback if the app is too slow. It is still a preview ([Firebase](https://firebase.google.com/docs/cloud-messaging/send/v2-api)). Move to it when it is final.

### Android rules

- **Permission.** From Android 13 the user must allow notifications. "Don't allow" blocks them all ([Android](https://developer.android.com/develop/ui/views/notifications/notification-permission)). Never ask on first open. Ask when the user sees the benefit.
- **Channels.** Promotions and service messages have separate channels, so a user can switch off one. After a channel is created, only the user can change its behaviour ([Android](https://developer.android.com/develop/ui/views/notifications/channels)). Choose the names and importance once, with care.
- **Taps.** A tap must open a screen directly. From Android 12 an app may not start a screen through a background step ([Android](https://developer.android.com/about/versions/12/behavior-changes-12)). The SDK puts the campaign ID in the screen's intent and records the tap when the screen opens.
- **Priority.** Promotions use normal priority and may arrive late on a sleeping phone. High priority is for urgent messages the user sees ([Firebase](https://firebase.google.com/docs/cloud-messaging/android-message-priority)).
- **Play policy.** Notifications may promote offers inside the company's own app. They may not promote another app or service ([Google Play](https://support.google.com/googleplay/android-developer/answer/9969861)).
- **No Google Play services.** Such phones get the inbox.

### Sending

- FCM's normal limit is 600,000 messages a minute for each project ([Firebase](https://firebase.google.com/docs/cloud-messaging/throttling-and-quotas)). Dwell starts slowly and stays below a limit the company sets, also to protect its own servers when many people open the app together.
- The list of people is fixed at the start and stored in PostgreSQL, one row for each person, until the campaign ends. After a restart the sender continues where it stopped.
- If FCM does not answer, Dwell cannot know whether the message was taken. It tries again with the same notification tag, so a second copy replaces the first on the phone.
- FCM keeps an undelivered message for up to four weeks unless told otherwise ([Firebase](https://firebase.google.com/docs/cloud-messaging/customize-messages/setting-message-lifespan)). Dwell always sets this to the campaign's end.
- The text passes through Google. Put no private data in it.

## Web and desktop: the inbox

The SDK asks Dwell for waiting messages when the person becomes active. This is the same request that fetches config and surveys, so it costs nothing extra.

1. **Ask** at start, when the window or tab becomes active again, and every 15 minutes while in use.
2. **Dwell answers** with messages that match the person, have not ended, and were not seen.
3. **The SDK shows one** at a time, highest importance first. The rest wait in a list the app can display.
4. **The result** goes into the normal offline queue.

**No row for each person.** A campaign for a million people is stored once, as a rule. The match is checked when a person asks. Only "seen", "opened" and "dismissed" are stored for each person. People who never return cost nothing.

| App | How it looks |
| --- | --- |
| Website | A card inside the page. No browser permission is needed |
| Tauri, Electron | A card in the window, or a system notification if the app runs in the tray and the team allows it |
| Native Rust | The SDK gives the message to the app, which draws it |

```ts
dwell.inbox.onMessage((m) => show(m));  // optional: the app draws its own
const waiting = await dwell.inbox.list();
```

Without Dwell, messages already fetched remain and can be shown until their end.

## One person, many platforms

- A person gets a campaign **once**. When it is opened or dismissed on one platform, the others stop showing it.
- Default order: push to the phone if it can be reached. If it is not opened after a time the team sets, the inbox shows it on the next active platform.
- A phone that is offline can still show a message that was already opened elsewhere. The result is stored as a repeat and does not count twice.
- People who are not signed in are reached for each install, as in [05-cross-platform.md](05-cross-platform.md).

## Protection for users

The company sets these limits in the admin app, under Settings, Notifications. Nothing needs a new app version.

| Setting | Starts as | Can be |
| --- | --- | --- |
| Promotions for each person | 3 in 7 days | Any number and period, or no limit |
| Quiet hours | 21:00 to 9:00, in the person's time zone | Any hours, for each weekday, or off |
| Promotions need agreement in the app | On | Off, after a warning |
| A second person approves a campaign | Off | On, for all campaigns or above an audience size |
| Highest sending speed | Set at installation | Any speed below the FCM limit |
| Who may send | Owners and editors | Any choice of roles |

**Two levels.** The whole installation has default values. Each project can use them or set its own. The screen shows which one applies.

**Who may change them.** Owners only. Every change goes to the audit log with the old and new value.

**When a change takes effect.** At once, also for campaigns already running. The server checks the limits for each person just before sending, and again when an inbox asks for messages. SDKs never hold the limits, so an old app version follows the new ones.

**Before saving,** the screen shows the effect, for example how many people would have got more messages last month.

**Turning off agreement** shows a warning, because the law may require it in the countries where the users live. Dwell cannot judge that. The Android permission is still needed for push.

These cannot be switched off:

- **"No more offers"** is on every inbox message and applies on all platforms at once.
- Someone who refused promotions does not get them, whatever the settings say.
- A service message must not carry an offer. Service messages ignore the weekly limit, and the campaign's author chooses whether quiet hours apply.
- **Late is worse than never.** If Dwell was down at the planned time, it sends only within the campaign's end and outside quiet hours. The others are marked as missed.
- A running campaign can be stopped. Messages FCM already has cannot be called back.

## Tracking

| Step | Means | Push | Inbox |
| --- | --- | --- | --- |
| Selected | Matches the audience | Dwell | When the person asks |
| Not reachable | No permission, no agreement, limit reached | Dwell, with the reason | The same |
| Sent | FCM accepted it. Not yet on the phone | Dwell | Does not apply |
| Failed | FCM refused it | Dwell, with the reason | Does not apply |
| Received | Arrived on the device | SDK | SDK |
| Shown | Visible to the person | SDK | SDK |
| Opened | Tapped, or a button, with its name | SDK | SDK |
| Dismissed | Swiped away or closed | SDK | SDK |
| Goal reached | The goal event, within the set time after opening | Dwell | Dwell |

| Rate | Formula |
| --- | --- |
| Delivery rate | Received / sent |
| **Click rate** | Opened / **shown** |
| Goal rate | Goal reached / opened |
| Opt-out rate | Turned promotions off within 24 hours / shown |

Rules for honest numbers:

- Each step counts once for each person and campaign.
- Click rate uses shown, not sent. Otherwise phones that are switched off look like a lack of interest.
- Steps recorded offline arrive later. The report shows when its numbers were last updated and marks the first 48 hours as incomplete.
- A phone that never reports back is "unknown", not "ignored".
- "Goal reached" means it happened after opening. It does not prove the notification caused it. For that, a campaign can keep back a random 10% who get nothing, and the report compares both groups.
- Without consent to analytics, the SDK reports no steps. The person counts as "not measured".

FCM has its own delivery statistics, which can be delayed by up to 24 hours ([Firebase](https://firebase.google.com/docs/cloud-messaging/understand-delivery)). Dwell can import them later to check its own.

## What is stored

| Record | Store |
| --- | --- |
| Campaign, texts, audience, goal | PostgreSQL |
| Push address and permission for each install | PostgreSQL |
| People selected for a push, until the campaign ends | PostgreSQL |
| Agreement to promotions, seen, opened, dismissed | PostgreSQL, so that limits and "once per person" are exact |
| Every step, for reports | ClickHouse |
| Sending speed, weekly limit counters | Valkey, rebuilt from PostgreSQL if lost |

## Screens

- **Campaigns:** list with state, shown, click rate and goal rate.
- **New campaign:** text with a preview for each platform, audience with its live size, time, end, goal, test send.
- **Report:** the steps as a funnel, by platform, version and language, with reasons for failure.
- **User page:** the messages this person got and what they did.
- **Settings, Notifications:** Firebase key and the limits above, for the installation and for each project.

## Tests

- One campaign to a person with web, desktop and Android: shown once, counted once.
- Phone offline for two days, then opened: every step arrives with the right time.
- App in front, in the background, closed, and stopped by force.
- Permission refused, one channel switched off, no Google Play services.
- Dwell stopped in the middle of sending to 100,000 test addresses: nobody is left out, and repeats replace the first copy.
- An app that has its own FCM service.
- A limit is changed while a campaign runs: the next person already follows it.
- User signs out, another signs in: no message for the wrong person.
- Behaviour on phones from makers that close background apps. The effect was not researched.
