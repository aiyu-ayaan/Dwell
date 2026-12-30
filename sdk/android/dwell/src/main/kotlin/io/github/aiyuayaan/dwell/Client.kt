package io.github.aiyuayaan.dwell

import androidx.work.ExistingWorkPolicy
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.atomic.AtomicInteger

private const val SESSION_ENDS = 30 * 60_000L
private const val SAME_LOOK = 10_000L
private const val ACTIVE_EVERY = 4 * 60_000L
private const val SEND_AFTER = 30_000L
private const val SEND_AT = 20
private const val MOST_EVENTS = 500
private const val MOST_BYTES = 900_000
private const val SECONDS = 30
private const val ASK_EVERY = 5 * 60_000L
private const val ASK_LASTS = 10_000L

/** Everything behind [Dwell]. State is touched only on `env.loop`. */
internal class Client(private val env: Env, private val controls: DwellControls) {
    @Volatile var status = DwellStatus()
        private set
    private lateinit var store: Store
    private lateinit var pause: Pause
    private var asker: Asker? = null

    private class Job(val event: Boolean, val work: () -> Unit)
    /** What the app called, in that order. */
    private val jobs = ConcurrentLinkedQueue<Job>()

    private var front = false
    /** The app was seen leaving the front, so what comes now happens in the background. */
    private var left = false
    /** There is an `app_opened` since the app last left the front. */
    private var opened = false

    private var sending = false
    /** When sending is due on the forward clock, null when nothing waits. */
    private var sendAt: Long? = null
    private var most = MOST_EVENTS
    private val drains = ArrayList<(Long?) -> Unit>()
    private var cancelTimer = {}

    private var addressProblem: String? = null
    private var sendProblem: String? = null
    private var linkProblem: String? = null
    private var trouble: String? = null
    private var choiceProblem: String? = null
    private var loginProblem: String? = null

    /** The login of the app. With it, `identify` and `reset` do nothing. */
    private var login: DwellLogin? = null
    /** Ask at the next turn. */
    private var wanted = true
    private var askedAt: Long? = null
    /** Until when the answer of the running question counts, null when none runs. */
    private var deadline: Long? = null
    private var question = 0
    /** Somebody the server refused may be tried once more after a start. */
    private var retry = true

    private val refusal = Refusal(env.folder)
    /** Calls of `setConsent` whose job has not run yet. */
    private val answers = AtomicInteger()
    private val agreed get() = store["consent"] == "yes" && !refusal.said
    /** Also no when the person said no on another device. */
    private val consent get() = agreed && store["elsewhere"].isEmpty()
    /** The app gave an answer in this process, so its place between the events is still to come. */
    @Volatile private var answered = false
    private val visitor get() = store["visitor"]

    init {
        env.loop.execute {
            guarded { controls.load(File(env.folder(), "controls.json")) }
            guarded {
                store = Store(File(env.folder(), "queue.db"), env.maxBytes)
                store.change {
                    if (!isId(store["install"])) store["install"] = uuid4()
                    if (!isId(visitor)) newVisitor()
                    if (!isId(store["session"])) store["session"] = ""
                }
                pause = Pause(env, store, "pause")
                // A process that was killed in the moment after its "yes".
                if (refusal.before) {
                    val yes = !answered
                    afterNo(if (yes) "yes" else "no", env.now())
                    if (yes) store.change { choose(true, env.now()) }
                }
                if (waiting()) sendAt = 0
            }
        }
    }

    // What the app does. Each is called from any thread and returns at once.

    fun begin(config: DwellConfig) = act {
        val url = usable(config.url)
        addressProblem = if (url != null) null else "The address must begin with https://. Nothing is sent."
        if (store["url"] != url.orEmpty() || store["key"] != config.appKey) {
            // The wait was for the old key or the old server.
            pause.over()
            store.change { store["controls_pause"] = ""; store["url"] = url.orEmpty(); store["key"] = config.appKey }
        }
        login = config.login
        asker = Asker(env, store, controls, config, ::act).also { it.front = front }
    }

    fun setConsent(analytics: Boolean) {
        val at = env.now()
        answered = true
        answers.incrementAndGet()
        refusal.set(!analytics)
        act {
            answers.decrementAndGet()
            if (refusal.before) afterNo("no", at)
            // Here a "yes" that was called just before a "no" finds the "no" already.
            if (analytics && refusal.said) return@act
            // The same answer again is not sent. An app may say it at each start, and that must not undo a no from another device.
            val news = store["said"] != (if (analytics) "yes" else "no") || analytics && store["elsewhere"].isNotEmpty()
            store.change {
                if (news) choose(analytics, at)
                store["elsewhere"] = ""
            }
            if (!analytics) withdraw(at = at) else if (!agreed || news) {
                val was = store["consent"] == "yes"
                store.change { store["consent"] = "yes" }
                if (front && (!was || store["session"].isEmpty())) record("app_opened", "{}", at)
            }
            wanted = analytics
        }
    }

    /** Kept until the server has it, also after a no. */
    private fun choose(agreed: Boolean, at: Moment) {
        store["said"] = if (agreed) "yes" else "no"
        store["choice"] = JSONObject().put("agreed", agreed).put("ts", at.wall).put("clock", at.clock).put("run", env.run)
            // Only when the server knows who this visitor is.
            .put("visitor", if (store["person"].isNotEmpty()) visitor else JSONObject.NULL).toString()
        sendAt = env.now().clock
        if (!front) env.work(ExistingWorkPolicy.KEEP, pause.left())
    }

    /** Like a no on this device, but nobody said it here, so it is not sent. It counts until a yes here or until another person. */
    private fun refuseElsewhere() {
        if (!consent) return
        store.change { store["elsewhere"] = "yes"; store["session"] = ""; store.deleteEventsAndLinks() }
        store.forgetDisk()
        opened = false
    }

    /** The trace goes last, so that a kill in between deletes again. */
    private fun afterNo(answer: String, at: Moment) {
        withdraw(answer, at)
        refusal.forget()
    }

    private fun withdraw(answer: String = "no", at: Moment = env.now()) {
        store.change {
            // Another process heard the no and may have ended before it could send it, or this one was killed in between.
            // Empty: a yes from before choices were sent.
            if (store["said"] == "yes" || store["said"].isEmpty() && store["consent"] == "yes") choose(false, at)
            store["consent"] = answer; store["session"] = ""; store.deleteEventsAndLinks() }
        store.forgetDisk()
        opened = false
    }

    fun track(name: String, props: Map<String, Any?>) {
        val at = env.now()
        val json = checked(name, props)
        jobs += Job(true) { if (json != null) record(name, json, at) else if (consent) store.change { store.count(Store.INVALID, 1) } }
        env.loop.execute(::next)
    }

    fun identify(token: String) = act {
        if (login != null) return@act ignored()
        // Not `consent`: a no from elsewhere was of the person before, and somebody else may be here now.
        if (!agreed) return@act
        val person = person(token)
        if (person == null) {
            linkProblem = "The sign-in token cannot be read."
            return@act
        }
        if (store["person"] == person) return@act
        store.change {
            if (store["person"].isNotEmpty() || store.link(visitor).let { it != null && it.person != person }) newVisitor()
            if (consent) link(person, token)
        }
    }

    fun reset() = act {
        if (login != null) return@act ignored()
        store.change { newVisitor() }
        store.forgetDisk()
    }

    fun loginChanged() = act { wanted = true }

    private fun ignored() { loginProblem = "identify and reset do nothing, because the library follows the login of the app." }

    /** A link that waits for the same person keeps what was tried already. */
    private fun link(person: String, token: String) {
        val waiting = store.link(visitor)
        if (waiting != null) store.delete(waiting) else store["tried"] = ""
        store["refused_sub"] = ""
        store["refused_gone"] = ""
        store["stale"] = ""
        store.addFirst(Ask.LINK, visitor, person, token, waiting?.tries ?: 0)
        sendAt = env.now().clock
    }

    /** The cases under `logins` in contract/cases.json. */
    private fun signedIn(who: DwellWho, fresh: Boolean) {
        if (!agreed) return
        val token = when (who) {
            DwellWho.Unknown -> return
            DwellWho.Nobody -> null
            is DwellWho.Token -> who.token
        }
        val person = token?.let(::person)
        if (token != null && person == null) {
            loginProblem = "The token of the login does not say who signed in."
            return
        }
        loginProblem = null
        val before = visitor
        store.change {
            val waiting = store.link(visitor)
            val before = waiting?.person ?: store["person"].ifEmpty { null }
            val refused = store["refused_sub"]
            if (token == null || person == null) {
                // Also after a refused sign-in: what that person did must not go to the next one.
                if (before != null || refused.isNotEmpty()) newVisitor()
                return@change
            }
            if (before == person) {
                // The token of a question for a saved one may be the one that just was too old. The fresh one is asked next.
                if (waiting != null && store["stale"] == visitor && fresh) link(person, token)
                return@change
            }
            if (before == null && refused == person) {
                if (store["refused_gone"].isNotEmpty() || !retry) return@change
            } else if (before != null || refused.isNotEmpty()) newVisitor()
            if (consent) link(person, token)
        }
        // As in reset().
        if (visitor != before) store.forgetDisk()
    }

    /** One question at a time, never without consent. Gives the milliseconds until the next look. */
    private fun askLogin(now: Moment): Long? {
        val login = login ?: return null
        if (!agreed) return null
        deadline?.let {
            if (now.clock < it) return it - now.clock
            deadline = null
        }
        val due = if (wanted) now.clock else if (front) (askedAt ?: 0) + ASK_EVERY else return null
        if (due > now.clock) return due - now.clock
        wanted = false
        askedAt = now.clock
        deadline = now.clock + ASK_LASTS
        val asked = ++question
        val fresh = store["stale"] == visitor
        fun done(who: DwellWho) = act {
            // A second or late answer does not count.
            if (asked != question || deadline == null) return@act
            deadline = null
            signedIn(who, fresh)
        }
        env.net.execute {
            try {
                login.ask(fresh, ::done)
            } catch (_: Exception) {
                done(DwellWho.Unknown)
            }
        }
        return ASK_LASTS
    }

    fun feedback(kind: FeedbackKind, score: Int?, message: String): Boolean {
        if (!valid(kind, score, message)) return false
        val id = uuid7(env.now().wall)
        act {
            val body = JSONObject().put("id", id).put("install", store["install"]).put("platform", "android").put("version", env.version)
                .put("kind", kind.name.lowercase()).put("score", score ?: JSONObject.NULL).put("message", message)
                .put("system", "android").put("system_version", env.system).put("device", env.device).put("language", env.language())
            store.change { store.addFirst(Ask.FEEDBACK, id, "", body.toString()) }
            sendAt = env.now().clock
            if (!front) env.work(ExistingWorkPolicy.KEEP, pause.left())
        }
        return true
    }

    fun setDetails(details: Map<String, Any?>) {
        val kept = simple(details)
        act { asker?.setDetails(kept) }
    }

    fun refresh(done: (Refresh) -> Unit) = act { asker?.refresh(done) ?: done(Refresh.FAILED) }

    fun flush() = act {
        pause.endEarly()
        if (waiting()) sendAt = env.now().clock
    }

    // What the phone does.

    fun toFront() {
        val at = env.now()
        act {
            front = true
            asker?.front = true
            pause.endEarly()
            asker?.pause?.endEarly()
            wanted = true
            // Somebody who only looked at a message did not open the app again.
            if (consent && alive(at) && store["last_run"] == env.run && at.clock - (store["closed"].toLongOrNull() ?: Long.MIN_VALUE / 2) < SAME_LOOK) opened = true
            if (consent && !(opened && alive(at))) record("app_opened", "{}", at)
        }
    }

    fun toBack() {
        val at = env.now()
        act {
            if (consent && alive(at)) {
                record("app_closed", "{}", at)
                store.change { store["closed"] = "${at.clock}" }
            }
            front = false
            asker?.front = false
            left = true
            opened = false
            if (waiting()) {
                sendAt = at.clock
                env.work(ExistingWorkPolicy.REPLACE, pause.left())
            }
        }
    }

    fun networkIsBack() = act {
        pause.endEarly()
        asker?.pause?.endEarly()
    }

    /** For the worker: sends until nothing waits or a wait begins. Gives the milliseconds of that wait, null when all is done. */
    fun drain(networkIsBack: Boolean, done: (Long?) -> Unit) = act {
        if (networkIsBack) pause.endEarly()
        if (waiting()) sendAt = env.now().clock
        drains += done
    }

    // From here on only on the loop.

    private fun act(work: () -> Unit) {
        jobs += Job(false, work)
        env.loop.execute(::next)
    }

    /**
     * Does the next job. Events that wait one behind the other are saved together, because each saving on its own waits for the disk.
     * Recording an event again in memory, after the storage failed, changes nothing outside the store that a second time would harm.
     */
    private fun next() {
        val first = jobs.poll() ?: return
        guarded {
            if (first.event) {
                val events = arrayListOf(first)
                while (events.size < MOST_EVENTS && jobs.peek()?.event == true) events += jobs.remove()
                store.change { events.forEach { it.work() } }
            } else first.work()
        }
        guarded(::turn)
    }

    /** The app must not fall with the library. */
    private fun guarded(work: () -> Unit) = try {
        work()
    } catch (e: Exception) {
        trouble = "${e.javaClass.simpleName}: ${e.message}"
        status = status.copy(problem = trouble)
    }

    private fun waiting() = store.events > 0 || store["choice"].isNotEmpty() || store.first(store["stale"]) != null

    /** Does what is due and sets the clock for the next time. */
    private fun turn() {
        val now = env.now()
        // While the app's own answer waits, the trace is for that job, which knows when the no was said.
        if (refusal.before && answers.get() == 0) afterNo("no", now)
        // Said by another process, or just before the last one was killed.
        if (store["consent"] == "yes" && refusal.said) withdraw()
        if (front && consent && now.clock - store.number("last_clock") >= ACTIVE_EVERY) record(if (alive(now)) "app_active" else "app_opened", "{}", now)
        if (!sending && sendAt.let { it != null && it <= now.clock } && pause.left() == 0L && store["url"].isNotEmpty()) send()
        val ask = asker?.turn()
        val who = askLogin(now)
        if (!sending && drains.isNotEmpty()) {
            val wait = if (waiting() && store["url"].isNotEmpty()) pause.left().coerceAtLeast(1) else null
            drains.forEach { it(wait) }
            drains.clear()
        }
        status = DwellStatus(
            store.events, DwellDropped(store.number(Store.FULL), store.number(Store.REFUSED), store.number(Store.INVALID)),
            store.number("sent").takeIf { it > 0 }, addressProblem ?: choiceProblem ?: linkProblem ?: sendProblem ?: loginProblem ?: trouble, store.inMemory,
            consent, store["elsewhere"].isNotEmpty(), store["stale"] == visitor && store.link(visitor) != null,
            (if (store["choice"].isEmpty()) 0 else 1) + store.messages(),
        )
        cancelTimer()
        val next = listOfNotNull(
            if (front && consent) store.number("last_clock") + ACTIVE_EVERY - now.clock else null,
            if (!sending && store["url"].isNotEmpty()) sendAt?.let { maxOf(it - now.clock, pause.left()) } else null,
            ask,
            who,
        ).minOrNull()
        cancelTimer = if (next != null) env.loop.later(next.coerceAtLeast(1)) { guarded(::turn) } else ({})
    }

    private fun alive(at: Moment): Boolean {
        if (store["session"].isEmpty()) return false
        if (store["last_run"] == env.run) return at.clock - store.number("last_clock") < SESSION_ENDS
        return at.wall - store.number("last_wall") in 0 until SESSION_ENDS
    }

    private fun newVisitor() {
        // The expired token of who leaves is of no use to anybody.
        if (store["stale"] == visitor) store.link(visitor)?.let(store::delete)
        store["visitor"] = uuid4()
        store["session"] = ""
        store["person"] = ""
        for (name in listOf("refused_sub", "refused_gone", "stale", "tried", "elsewhere")) store[name] = ""
        linkProblem = null
        opened = false
    }

    private fun record(name: String, props: String, on: Moment) {
        if (!consent) return
        val fresh = !alive(on)
        val at = if (fresh) on else afterTheLast(on)
        // shortcut: a process that the system starts in the background cannot be told from an opening app before its first activity,
        // so a track there begins its session with app_opened. When reports must tell them apart, wait for the first activity.
        val open = name == OPENED || fresh && (front || !left)
        store.change {
            if (fresh) store["session"] = uuid4()
            if (open && name != OPENED) insert(OPENED, "{}", Moment(at.wall - 1, at.clock - 1))
            insert(name, props, at)
            store["last_run"] = env.run
            store["last_clock"] = "${at.clock}"
            store["last_wall"] = "${at.wall}"
        }
        if (open) opened = true else if (fresh) opened = false
        val now = env.now().clock
        if (sendAt == null && !front) env.work(ExistingWorkPolicy.KEEP, maxOf(SEND_AFTER, pause.left()))
        sendAt = if (store.events >= SEND_AT) now else minOf(sendAt ?: Long.MAX_VALUE, now + SEND_AFTER)
    }

    /** Reports see no order between two events of the same time. Both clocks move together, so the time of sending stays right. */
    private fun afterTheLast(at: Moment): Moment {
        if (store["last_run"] != env.run) return at
        val clock = store.number("last_clock") + 1 - at.clock
        // More than a second is a clock that was set back.
        val wall = (store.number("last_wall") + 1 - at.wall).takeIf { it <= 1000 } ?: 0
        val more = maxOf(clock, wall, 0)
        return Moment(at.wall + more, at.clock + more)
    }

    private fun insert(name: String, props: String, at: Moment) {
        val id = uuid7(at.wall)
        store.add(id, name, at.wall, at.clock, env.run, """{"event_id":"$id","ts":${at.wall},"visitor":"$visitor","session":"${store["session"]}",""" +
            """"name":${JSONObject.quote(name)},"version":${JSONObject.quote(env.version)},"props":$props}""")
    }

    private fun send() {
        // First, and also after a no.
        val choice = store["choice"]
        if (choice.isNotEmpty()) {
            val kept = parse(choice)
            if (kept == null) store.change { store["choice"] = "" } else return sendChoice(choice, kept)
        }
        val first = store.change { store.first(store["stale"]) }
        if (first != null) {
            val body = if (first.ask == Ask.FEEDBACK) first.text else JSONObject().put("install", store["install"]).put("visitor", first.id)
                .put("platform", "android").put("token", first.text).toString()
            return request(first.ask, first.id, body, 1) { verdict, answer -> answered(first, verdict, answer) }
        }
        if (!consent) {
            sendAt = null
            return
        }
        val events = store.change { store.batch(env.run, most, MOST_BYTES) }
        if (events.isEmpty()) {
            sendAt = null
            return
        }
        val now = env.now()
        val oldest = events[0]
        // The present time on the clock that these events were recorded with, also when that clock was changed since.
        val sentAt = if (oldest.run == env.run) oldest.ts + now.clock - oldest.clock else now.wall
        val batch = uuid7(now.wall)
        val body = """{"batch":"$batch","sent_at":$sentAt,"install":"${store["install"]}","platform":"android","events":[${events.joinToString(",") { it.body }}]}"""
        request(Ask.BATCH, batch, body, events.size) { verdict, _ -> answered(events, verdict) }
    }

    private fun sendChoice(text: String, choice: JSONObject) {
        val now = env.now()
        val ts = choice.optLong("ts")
        val visitorThen = choice.opt("visitor") as? String
        val body = JSONObject().put("install", store["install"]).put("visitor", visitorThen ?: JSONObject.NULL).put("platform", "android")
            .put("sent_at", if (choice.optString("run") == env.run) ts + now.clock - choice.optLong("clock") else now.wall)
            .put("choices", JSONArray().put(JSONObject().put("purpose", "analytics").put("agreed", choice.optBoolean("agreed")).put("at", ts)))
        val install = store["install"]
        request(Ask.CONSENT, install, body.toString(), 1) { verdict, _ ->
            // Somebody chose again meanwhile. That one comes next, and its answer counts.
            if (store["choice"] == text && (verdict is Do.Delete || verdict == Do.Drop)) {
                store.change { store["choice"] = "" }
                if (verdict is Do.Delete) {
                    choiceProblem = null
                    store.change { store["sent"] = "${env.now().wall}" }
                    // After a no here it is refused anyway, and that is no news from elsewhere.
                    if (choice.optBoolean("agreed") && verdict.receipt.lists("refused_purposes", "analytics") && (visitorThen == null || visitorThen == visitor)) refuseElsewhere()
                } else choiceProblem = "Dwell refused the answer about consent."
            }
        }
    }

    private fun request(ask: Ask, id: String, body: String, size: Int, answered: (Do, Answer) -> Unit) {
        sending = true
        val base = store["url"]
        val key = store["key"]
        env.net.execute {
            val answer = env.proof.send(base, ask.path, key, body, "", SECONDS, env.loop::later)
            act {
                sending = false
                val verdict = judge(ask, id, answer).let { if (it == Do.Split && size == 1) Do.BackOff else it }
                when (verdict) {
                    is Do.Wait -> { sendProblem = words(answer); pause.asked(verdict.seconds) }
                    Do.BackOff -> { sendProblem = words(answer); pause.failed() }
                    else -> { sendProblem = null; pause.over() }
                }
                answered(verdict, answer)
                sendAt = if (waiting()) env.now().clock else null
            }
        }
    }

    private fun answered(row: First, verdict: Do, answer: Answer) = store.change {
        // It is gone when consent was withdrawn or a newer token took its place.
        if (!store.has(row)) return@change
        val current = row.id == visitor
        when (verdict) {
            is Do.Delete -> {
                store.delete(row)
                store["sent"] = "${env.now().wall}"
                if (row.ask == Ask.LINK) {
                    linkProblem = null
                    if (current) {
                        store["person"] = row.person
                        if (verdict.receipt.lists("refused_purposes", "analytics")) refuseElsewhere()
                    }
                }
            }
            Do.Fresh, Do.Drop -> {
                if (verdict == Do.Fresh && current && login != null && store["tried"] != visitor) {
                    store["tried"] = visitor
                    store["stale"] = visitor
                    wanted = true
                } else {
                    store.delete(row)
                    if (row.ask != Ask.LINK) sendProblem = "Dwell refused a piece of feedback."
                    else {
                        linkProblem = "The sign-in token was refused. A new one is needed."
                        if (current) {
                            store["refused_sub"] = row.person
                            store["refused_gone"] = if (because(answer, "deleted")) "yes" else ""
                            store["stale"] = ""
                            // Too old, and no login to ask yet: a later one may still bring a fresh token.
                            if (verdict == Do.Drop || login != null) retry = false
                        }
                    }
                }
            }
            Do.NewVisitor -> {
                store.delete(row)
                if (current && row.tries == 0) {
                    newVisitor()
                    store.addFirst(Ask.LINK, visitor, row.person, row.text, 1)
                } else {
                    if (current) {
                        store["refused_sub"] = row.person
                        retry = false
                    }
                    linkProblem = "This visitor already belongs to somebody else."
                }
            }
            else -> {}
        }
    }

    private fun answered(events: List<Event>, verdict: Do) {
        when (verdict) {
            is Do.Delete -> {
                most = MOST_EVENTS
                val refused = verdict.receipt.optJSONArray("refused") ?: JSONArray()
                val ids = (0 until refused.length()).mapTo(HashSet()) { refused.optString(it) }
                store.change {
                    store.count(Store.REFUSED, events.count { it.id in ids && it.name != Store.DROPPED })
                    store.delete(events)
                    store["sent"] = "${env.now().wall}"
                }
                if (verdict.receipt.lists("deleted_visitors", visitor)) {
                    val person = store["person"]
                    store.change {
                        newVisitor()
                        if (person.isNotEmpty()) { store["refused_sub"] = person; store["refused_gone"] = "yes" }
                    }
                } else if (verdict.receipt.lists("refused_visitors", visitor) && store["choice"].isEmpty()) refuseElsewhere()
                // A choice that still waits is newer than a refusal in this receipt, and its own answer decides.
                reportDropped()
            }
            Do.Split -> most = events.size / 2
            else -> {}
        }
    }

    /** Only in front: time in the background is not use. The numbers are kept until then. */
    private fun reportDropped() {
        val reasons = listOf(Store.FULL, Store.REFUSED, Store.INVALID)
        if (!front || !consent || reasons.all { store.number(it) == 0L }) return
        store.change {
            record(Store.DROPPED, JSONObject().apply { reasons.forEach { put(it, store.number(it)) } }.toString(), env.now())
            reasons.forEach { store[it] = "" }
        }
    }

    private companion object { const val OPENED = "app_opened" }
}
