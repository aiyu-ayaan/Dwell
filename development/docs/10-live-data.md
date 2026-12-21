# Live data

Status: the owner decided on 2026-12-21 that Dwell shows live data as much as possible. How it works below is proposed. Nothing is built, and the numbers without a source are design choices to test.

## What is live

| Data | How soon the team sees it |
| --- | --- |
| People using the apps now, latest activity | About 1 second |
| A new app connecting for the first time | About 1 second |
| Feedback, changes to controls by a teammate, connection errors | About 1 second |
| Results of a running campaign | About 5 seconds |
| Today's people, visits and places | Up to 1 minute. People are counted again, never added up |
| Retention, funnels and older days | When the page opens, then at most every 15 minutes |
| Search Console, Google Analytics, Google Play | When the service has the numbers. See below |

**Other services cannot be live.** Search Console publishes after 2 to 3 days, and Google Play sends some reports once a month ([04-integrations.md](04-integrations.md)). Dwell asks as often as each service's limits allow and always shows how old the numbers are.

**Late events change old numbers.** A phone that was offline sends yesterday's events today. That is correct, and the page says so.

## Admin app: one WebSocket

```text
 apps ─► intake ─► queue ─► ClickHouse ─► reports
                     │                       │
                     └─► live counter ─► live hub ─► WebSocket ─► every open page
 controls, feedback, connections (PostgreSQL) ─┘
```

1. A browser tab opens one WebSocket after the normal sign-in. The server checks the session, the origin of the page and the person's role.
2. The page says which app and which data it shows. The server sends nothing else.
3. It first gets the present state, then changes. Every message has a rising number. If one is missing, the page asks for the full state again.
4. A report is calculated once for everybody who has it open, not once for each tab.
5. A hidden tab stops listening.

**When the connection breaks,** the page keeps its numbers, says "Not live" with the time, and tries again after a random and growing pause. If WebSockets are blocked, for example by a company network, it asks every 30 seconds instead. The page never looks live when it is not.

**On the screen.** Moving content can be paused. Screen readers are not told about every new line. A number changes in place, without animation.

## Apps: a live connection while in use

The libraries open one WebSocket while the app is in front, if the team allows it for that app. The server uses it only to say "something changed":

- a control was changed or switched off for everyone
- a message is waiting in the inbox
- a survey became available

The app then fetches the value with its normal request. So there is one way to get values, and a lost hint does no harm. The request every 15 minutes and at each start stays.

| Goes through | What | Why |
| --- | --- | --- |
| WebSocket | Hints that something changed | Fast, and may be lost |
| Normal request in batches | Events | A batch needs a receipt before the device deletes anything. The offline rules in [07](07-client-libraries.md) do not change |
| FCM | Messages to a closed Android app | Android stops connections in the background |

Rules:

- An app must work the same without the live connection.
- The connection closes when the app goes to the background.
- An app key can only hear hints for its own app, never numbers or people.
- After a restart of the server, apps come back at random moments, and the server limits how many it accepts at once. Phase 0 showed why: without a limit the server drowned ([09](09-phase-0-results.md)).
- A live connection costs battery on a phone, so on Android it starts switched off.

## To test before building

- [ ] How much memory 10,000 and 100,000 open connections need
- [ ] All connections return at once after a restart
- [ ] A change to a control reaches an open app: how long it takes, and what happens if the hint is lost
- [ ] Messages arrive in the wrong order or twice
- [ ] Two copies of the server behind a load balancer
- [ ] Battery use on Android with the connection on and off
