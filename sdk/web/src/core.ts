// The client itself: who, when, and sending. Browser tabs and the Electron main process share all of it.
import { Config, type ControlOptions, type Controls, type Details } from './controls.ts';
import { type Login, type SignedIn, Follower } from './login.ts';
import { type Platform, type Server, Wait, ask, why } from './platform.ts';
import { type Answer, type Kind, type Props, type Request, type Verdict, MAX_BATCH, MAX_EVENTS, MAX_LAST, address, because, goodEvent, goodFeedback, goodVersion, isGroup, json, judge, lists, parse, subject, uuid } from './rules.ts';
import { type Item, type Lost, type Row, counts } from './store.ts';

export interface Options {
  /** Where Dwell runs, best a domain of your own. `https`, or `http` on the own computer. */
  url: string;
  /** Public. It says which app this is and cannot read anything. */
  appKey: string;
  /** The version of the app, for example "2.1.0". At most 50 letters, the rest is cut off. */
  version: string;
  controls?: ControlOptions;
  /** How to find out who is signed in. The library then follows the login by itself, and the app calls neither `identify` nor `reset`. */
  login?: Login | Login['token'];
}

export interface Status {
  consent: boolean;
  /** The person said no on another device, so nothing is recorded here either. The app may ask again. */
  refusedElsewhere: boolean;
  /** The token of the login was too old, and a fresh one is asked for. */
  needsToken: boolean;
  /** Events that wait on the device. */
  waiting: number;
  /** Choices about consent, sign-in links and feedback that wait on the device. */
  messages: number;
  /** Lost since the last report to Dwell: the queue was full, the server refused them, or they had no valid form. */
  dropped: Lost;
  /** When something last arrived, in milliseconds since 1970. */
  lastSent: number | null;
  problem: string | null;
  /** False when the storage cannot be used, so everything is lost at the end of the page or process. */
  saved: boolean;
}

/** The same for an app and for a page behind the bridge. Nothing here throws or waits for the network. */
export interface Dwell {
  /** Before the first `true` no event is kept or sent. `false` deletes what waits. The answer is remembered and sent to Dwell: a no of somebody who is signed in counts on all their devices. */
  setConsent(analytics: boolean): void;
  track(name: string, props?: Props): void;
  /** Only without `login` in the options. After a sign-in, with a token from your backend. Can be called at each start. Does nothing without consent. */
  identify(token: string): void;
  /** Only without `login` in the options. At sign-out. */
  reset(): void;
  /** Says whether it is valid. It is sent as soon as possible. */
  feedback(kind: Kind, score: number | null, message?: string): boolean;
  setDetails(details: Details): void;
  /** For apps with windows: whether somebody uses the app now. A website finds this out by itself. */
  setInUse(inUse: boolean): void;
  status(): Promise<Status>;
  /** Sends now, unless the server asked for a pause. */
  flush(): Promise<void>;
  /** A short last attempt before the end. */
  close(): Promise<void>;
  readonly config: Controls;
}

/** `last` is the time of the newest event, `front` the one of the last `app_opened` or `app_closed`. */
interface Session { id: string; last: number; front: number }
/** What somebody allowed or not, until the server has it. `visitor` only when the server knew who that was. */
interface Choice { agreed: boolean; ts: number; forward: number; run: string; visitor: string | null }
/** Somebody whose sign-in the server does not take, but who used the present visitor. */
interface Refused { sub: string; deleted: boolean }

const MINUTE = 60_000, SESSION = 30 * MINUTE, SIGN = 4 * MINUTE, SOON = 30_000, MANY = 20, REQUEST_SECONDS = 30, ENVELOPE = 500, MOMENT = 10_000;

export class Core implements Dwell {
  readonly config: Config;
  private out: Platform;
  private server: Server;
  private version: string;
  private wait: Wait;
  private run = uuid();
  /** What went wrong, by the kind of request, until the same thing works again. */
  private trouble: Partial<Record<Request | 'address' | 'login', string>> = {};
  private inUse = false;
  /** Whether `app_opened` was recorded, or was not needed, for the present stay in front. */
  private opened = false;
  private returns = false;
  private touched = 0;
  private closed = false;
  private again = false;
  private running?: Promise<void>;
  private last: Promise<void> = Promise.resolve();
  /** Events that the last request of a hidden page carries now. */
  private flying = new Set<string>();
  private limit = MAX_EVENTS;
  private cancel = new AbortController();
  private follower?: Follower;
  /** The app or a page gave its login, so `identify` and `reset` do nothing. */
  private follows = false;
  /** Somebody the server refused may be tried once more after a start. On a website that is a new visit, not each page. */
  private retry: boolean;
  private stopSending?: () => void;
  private stopTicking?: () => void;

  constructor(given: Options, out: Platform) {
    const options = { ...given }; // also when an app in plain JavaScript gives nothing
    this.out = out;
    this.version = goodVersion(options.version);
    const to = address(options.url);
    this.server = { appKey: options.appKey, base: 'base' in to ? to.base : undefined };
    if ('wrong' in to) this.trouble.address = to.wrong;
    // A new key or address is not the one that has to wait, for example a day after a wrong key.
    const { store } = out, target = `${options.url} ${options.appKey}`;
    if (store.get('target') !== target) for (const [key, value] of [['wait', null], ['config.wait', null], ['target', target]] as const) store.set(key, value);
    this.wait = new Wait(out, 'wait');
    this.config = new Config(out, this.server, options.controls ?? {}, () => ({ install: this.id('install'), platform: out.name, version: this.version, ...out.about() }), () => this.using());
    this.retry = !out.pages || !this.session();
    if (out.off) return;
    if (!out.pages) this.wait.early();
    if (store.get('consent') === '0' || store.get('elsewhere')) void store.forget(); // an end in the middle of a refusal
    if (options.login) {
      this.follows = true;
      this.follower = new Follower(options.login, { later: out.clock.later, using: () => this.using(), may: () => this.agreed, fresh: () => this.needsToken(), says: (who, fresh) => this.signedIn(who, fresh) });
      void this.follower.ask();
    }
    this.config.plan();
    void this.sendWaiting();
  }

  // Who

  private get now() { return this.out.clock.now(); }
  /** What was said on this device. */
  private get agreed() { return !this.out.off && !this.closed && this.out.store.get('consent') === '1'; }
  /** Whether anything may be recorded and sent about this person. */
  private get consent() { return this.agreed && !this.out.store.get('elsewhere'); }
  private id(key: 'install' | 'visitor'): string {
    const known = this.out.store.get(key), id = known ?? uuid();
    if (!known) this.out.store.set(key, id);
    return id;
  }
  /** The person of the present visitor. `done` once the server has answered. */
  private person(): { sub: string; done: boolean } | null { const p = parse(this.out.store.get('person')); return isGroup(p) ? p as { sub: string; done: boolean } : null; }
  private setPerson(sub: string, done: boolean) { this.out.store.set('person', json({ sub, done })); }

  /** The running session, or null when the next event starts a new one. */
  private session(): Session | null {
    const s = parse(this.out.store.get('session')) as Session | null;
    return s && Math.abs(this.now - s.last) < SESSION ? s : null;
  }

  setConsent(analytics: boolean) {
    const { store } = this.out, yes = analytics === true, news = store.get('said') !== (yes ? '1' : '0') || yes && !!store.get('elsewhere');
    store.set('consent', yes ? '1' : '0');
    // The same answer again is not sent. An app may say it at each start, and that must not undo a no from another device.
    if (news && !this.out.off && !this.closed) this.choose(yes);
    store.set('elsewhere', null);
    this.consentChanged();
    void this.send();
  }
  /** Kept in the small values, so it survives a page that closes now. */
  private choose(agreed: boolean) {
    const choice: Choice = { agreed, ts: this.now, forward: this.out.clock.forward(), run: this.run, visitor: this.person()?.done ? this.out.store.get('visitor') : null };
    this.out.store.set('choice', json(choice));
    this.out.store.set('said', agreed ? '1' : '0');
  }
  /** Like a no on this device, but nobody said it here, so it is not sent. It counts until a yes here or until another person. */
  private refuseElsewhere() {
    if (!this.consent) return;
    this.out.store.set('elsewhere', '1');
    this.consentChanged();
  }
  /** Also called when another tab changed it. */
  consentChanged() {
    if (this.consent) { if (this.inUse) this.open(); this.tick(); void this.follower?.ask(); return; }
    this.cancel.abort(); this.cancel = new AbortController();
    this.opened = false;
    this.out.store.set('session', null);
    if (!this.person()?.done) this.out.store.set('person', null);
    void this.out.store.forget();
  }

  identify(token: string) {
    if (this.follows) return this.ignored();
    if (!this.agreed) return;
    const sub = subject(token), person = this.person();
    if (!sub) { this.trouble.identify = 'The token does not say who signed in.'; return; }
    delete this.trouble.identify;
    if (person?.sub === sub && person.done) return;
    if (person && person.sub !== sub) this.newVisitor();
    void this.link(sub, token);
  }
  private ignored() { this.trouble.login = 'identify and reset do nothing, because the library follows the login of the app.'; }

  private async link(sub: string, token: string) {
    if (!this.consent) return;
    this.setPerson(sub, false);
    this.out.store.set('refused', null);
    const waits = await this.waitingLink();
    // A retry that waits keeps what was tried already.
    await this.out.store.put({ id: this.id('visitor'), link: waits?.link.sub === sub ? { ...waits.link, token, stale: false } : { sub, token, again: false } });
    void this.send();
  }
  /** The link of the present visitor, while it waits. */
  private async waitingLink() {
    const visitor = this.out.store.get('visitor'), item = (await this.out.store.items()).find(i => i.id === visitor);
    return item && 'link' in item ? item : undefined;
  }
  protected async needsToken() { return !!(await this.waitingLink())?.link.stale; }
  private refused(): Refused | null { const r = parse(this.out.store.get('refused')); return isGroup(r) ? r as unknown as Refused : null; }
  private refuse(sub: string, deleted: boolean, final = true) { if (final) this.retry = false; this.out.store.set('refused', json({ sub, deleted })); }

  /** A page behind the bridge tells who is signed in there. */
  protected loginSays(who: SignedIn) { this.follows = true; return this.signedIn(who, true); }

  /** The cases under `logins` in contract/cases.json. One tab at a time, so that two tabs do not make two new visitors. */
  private signedIn(who: SignedIn, fresh: boolean) {
    return this.out.alone(async () => {
      if (!this.agreed || who !== null && typeof who !== 'string') return;
      const sub = who && subject(who), person = this.person(), refused = this.refused();
      if (who !== null && !sub) { this.trouble.login = 'The token of the login does not say who signed in.'; return; }
      delete this.trouble.login;
      // Also after a refused sign-in: what that person did must not go to the next one.
      if (!sub) { if (person || refused) this.newVisitor(); return; }
      if (person?.sub === sub) {
        // Missing: the page was closed between the two steps of link().
        const waits = person.done ? null : await this.waitingLink();
        if (waits === undefined && !this.person()?.done) return this.link(sub, who!);
        // The token of a question for a saved one may be the one that just was too old. The fresh one is asked next.
        if (waits?.link.stale && fresh) { await this.out.store.put({ id: waits.id, link: { ...waits.link, token: who!, stale: false } }); void this.send(); }
        return;
      }
      if (!person && refused?.sub === sub) { if (refused.deleted || !this.retry) return; } else if (person || refused) this.newVisitor();
      await this.link(sub, who!);
    }, 'login');
  }

  /** The next event gives the new visitor and session their IDs, so somebody who only signs out is not a new person. */
  private newVisitor() {
    const { store } = this.out, elsewhere = store.get('elsewhere');
    for (const key of ['visitor', 'session', 'person', 'refused', 'elsewhere']) store.set(key, null);
    delete this.trouble.identify;
    if (elsewhere) this.consentChanged(); // that no was of the person who left
  }
  reset() { if (this.follows) this.ignored(); else this.newVisitor(); }

  // What happens

  track(name: string, props?: Props) {
    if (!this.consent) return;
    const text = goodEvent(name, props);
    if (text !== null) return this.record(name, text);
    this.trouble.batch = `The event "${String(name).slice(0, 100)}" was not kept. A name has 1 to 100 letters, and the properties are one object of at most 8 KB and 20 levels.`;
    void this.out.store.lose(1);
  }

  /** The library's own events never start a visit, apart from `app_opened`. */
  private record(name: string, props = '{}', reported?: Lost) {
    if (!this.consent) return;
    let session = this.session();
    if (!session) {
      if (name === 'app_closed' || name === 'events_dropped') return;
      session = { id: uuid(), last: 0, front: 0 };
      if (name === 'app_active') name = 'app_opened';
      else if (name !== 'app_opened') session = this.keep('app_opened', '{}', session, undefined, -1);
    }
    this.keep(name, props, session, reported);
  }

  /** Two events of a session are never at the same time. Reports could not tell which came first. */
  private keep(name: string, props: string, session: Session, reported?: Lost, shift = 0): Session {
    const { store, clock } = this.out, { now } = this, ahead = session.last + 1 - now;
    if (ahead > 0 && ahead < MOMENT) shift = ahead; // more than that is a clock that was set back
    const ts = now + shift, id = uuid(ts), next = { id: session.id, last: ts, front: name === 'app_opened' || name === 'app_closed' ? ts : session.front };
    const text = `${json({ event_id: id, ts, visitor: this.id('visitor'), session: session.id, name, version: this.version }).slice(0, -1)},"props":${props}}`;
    store.set('session', json(next));
    void store.add({ id, name, ts, forward: clock.forward() + shift, run: this.run, text, size: new TextEncoder().encode(text).length }, reported)
      .then(waiting => waiting >= MANY ? this.send() : this.soon());
    return next;
  }

  feedback(kind: Kind, score: number | null, message = ''): boolean {
    if (typeof message === 'string') message = message.trim();
    if (this.closed || !goodFeedback(kind, score, message)) return false;
    if (!this.out.off) void this.out.store.put({ id: uuid(this.now), feedback: { version: this.version, kind, score: score ?? null, message, ...this.out.about(), device: this.out.device?.() } }).then(() => this.send());
    return true;
  }

  setDetails(details: Details) { this.config.setDetails(details); }

  // In use

  private using() { return this.inUse && this.now - this.touched < this.out.idle; }

  setInUse(inUse: boolean) {
    if (this.out.off || this.closed) return;
    if (inUse === true) {
      if (this.inUse) return this.touch();
      this.touched = this.now;
      this.inUse = true;
      this.open();
      this.tick();
      if (this.returns) this.wake(); else if (!this.out.pages) this.config.plan();
      void this.follower?.ask();
      this.returns = true;
    } else if (this.inUse) {
      this.inUse = this.opened = false;
      this.stamp();
      if (!this.elsewhere()) this.record('app_closed');
      this.sendLast();
      void this.last.then(() => this.send());
    }
  }

  /** Coming to the front. Not again after `track` has just started the visit, nor when the app was in front a moment ago, for example in another tab or on the page before. */
  private open() {
    if (this.opened || !this.consent) return;
    this.opened = true;
    const session = this.session();
    if (!session || Math.abs(this.now - session.front) >= MOMENT && !this.elsewhere()) this.record('app_opened');
    this.stamp();
  }

  /** Each visible page of a website leaves the time here, so the last one that goes away is the end. */
  private pages(): Record<string, unknown> { const p = parse(this.out.store.get('pages')); return isGroup(p) ? p : {}; }
  private fresh(at: unknown) { return Math.abs(this.now - Number(at)) < this.out.idle; }
  private elsewhere() { return this.out.pages && Object.entries(this.pages()).some(([page, at]) => page !== this.run && this.fresh(at)); }
  private stamp() {
    if (!this.out.pages) return;
    const others = Object.entries(this.pages()).filter(([page, at]) => page !== this.run && this.fresh(at)), all = this.inUse ? [...others, [this.run, this.now]] : others;
    this.out.store.set('pages', all.length ? json(Object.fromEntries(all)) : null);
  }

  /** Somebody moved, typed or touched. */
  touch() {
    const pause = this.now - this.touched;
    this.touched = this.now;
    if (!this.inUse || pause < Math.min(this.out.idle, SESSION)) return;
    if (!this.session()) { this.opened = false; this.open(); } // the visit ended while nobody was there
    this.tick(); this.config.plan(); void this.follower?.ask();
  }

  /** The network returned or the app came to the front. */
  wake() { if (this.closed) return; this.wait.early(); this.config.early(); void this.sendWaiting(); }

  /** A sign of life every 4 minutes. Without it, reading for 10 minutes would count as nothing. */
  private tick() {
    this.stopTicking?.();
    if (!this.using() || this.closed) return;
    this.stamp();
    const last = this.session()?.last;
    let due = last === undefined ? SIGN : Math.min(last + SIGN - this.now, SIGN);
    if (due <= 0) { this.record('app_active'); due = SIGN; }
    this.stopTicking = this.out.clock.later(due, () => { if (!this.session() && this.using()) this.record('app_active'); this.tick(); });
  }

  // Sending

  private soon(ms = SOON) { this.stopSending ??= this.out.clock.later(ms, () => { this.stopSending = undefined; void this.send(); }); }
  private pauseSending() { this.stopSending?.(); this.stopSending = undefined; }

  private async sendWaiting() {
    const { store } = this.out;
    if (store.get('choice') || (await store.waiting()).events || (await store.items()).length) await this.send();
  }

  private send(): Promise<void> {
    this.again = true;
    if (this.out.off || this.closed) return Promise.resolve();
    return this.running ??= this.out.alone(async () => {
      this.pauseSending();
      while (this.again) { this.again = false; await this.round(); }
    }).catch(() => { this.again = false; this.wait.after({ do: 'back_off' }, 'Sending is not possible now.'); }).finally(() => { this.running = undefined; this.next(); });
  }
  /** After the waiting time, if there is one. */
  private next() {
    if (this.closed) return;
    const left = this.wait.left();
    if (left > 0) { this.pauseSending(); this.soon(left); } else if (this.again) { this.pauseSending(); this.soon(0); }
  }

  private async round() {
    const { store } = this.out;
    // Another process heard a no and may have ended before it could send it, or this one was killed in between.
    if (store.get('consent') === '0' && store.get('said') === '1') this.choose(false);
    while (this.server.base && !this.closed && this.wait.left() <= 0) {
      // First, and also after a no, when only this and feedback may be sent.
      const kept = store.get('choice'), choice = parse(kept);
      if (isGroup(choice)) { await this.sendChoice(kept!, choice as unknown as Choice); continue; }
      const items = await store.items(), visitor = store.get('visitor');
      // Nobody can give a fresh token for who left.
      for (const i of items) if ('link' in i && i.link.stale && i.id !== visitor) await store.take(i.id);
      const item = items.find(i => !('link' in i && i.link.stale));
      if (item) { await this.sendItem(item); continue; }
      if (!this.consent) return;
      const rows = this.sameAge((await store.first(this.limit, MAX_BATCH - ENVELOPE)).filter(row => !this.flying.has(row.id)));
      if (!rows.length || !this.consent) return;
      if (await this.sendRows(rows) && this.inUse && this.consent) await this.report();
    }
  }

  private post(path: string, body: string, keepalive = false) { return ask(this.out, this.server, path, body, REQUEST_SECONDS, { keepalive: keepalive || path === '/v1/consent', signal: path === '/v1/feedback' || path === '/v1/consent' ? undefined : this.cancel.signal }); }

  private async sendChoice(kept: string, choice: Choice) {
    const { store } = this.out, { agreed, ts, visitor } = choice, install = this.id('install');
    const answer = await this.post('/v1/consent', json({ install, visitor, platform: this.out.name, sent_at: this.sentAt(choice), choices: [{ purpose: 'analytics', agreed, at: ts }] })), verdict = judge('consent', answer, install);
    // Somebody chose again meanwhile. That one comes next, and its answer counts.
    const last = store.get('choice') === kept;
    if (verdict.do === 'delete') this.arrived('consent');
    else if (verdict.do === 'drop') this.trouble.consent = 'Dwell refused the answer about consent.';
    else return this.later(verdict, answer);
    if (!last) return;
    store.set('choice', null);
    // After a no here it is refused anyway, and that is no news from elsewhere.
    if (verdict.do === 'delete' && agreed && lists(answer, 'refused_purposes', 'analytics') && (!visitor || visitor === store.get('visitor'))) this.refuseElsewhere();
  }

  private async sendItem(item: Item) {
    const { store } = this.out, install = this.id('install'), platform = this.out.name;
    if ('feedback' in item) {
      const answer = await this.post('/v1/feedback', json({ id: item.id, install, platform, ...item.feedback })), verdict = judge('feedback', answer, item.id);
      if (this.closed) return;
      if (verdict.do === 'delete') this.arrived('feedback');
      else if (verdict.do === 'drop') this.trouble.feedback = 'Dwell refused a feedback.';
      else return this.later(verdict, answer);
      return store.take(item.id);
    }
    if (!this.consent) return store.take(item.id);
    const { sub, token, again } = item.link, current = () => this.consent && store.get('visitor') === item.id;
    const answer = await this.post('/v1/identify', json({ install, visitor: item.id, platform, token })), verdict = judge('identify', answer, item.id);
    if (!this.consent) return;
    // A newer token for the same visitor may have come while this one was on its way.
    const newest = (await store.items()).find(i => i.id === item.id);
    if (!newest || !('link' in newest)) return;
    if (newest.link.token !== token && verdict.do !== 'delete') return;
    if (verdict.do === 'delete') { this.arrived('identify'); if (current()) { this.setPerson(sub, true); if (lists(answer, 'refused_purposes', 'analytics')) this.refuseElsewhere(); } }
    else if (verdict.do === 'fresh' && current() && this.follows && !item.link.tried) {
      await store.put({ id: item.id, link: { ...item.link, tried: true, stale: true } });
      return void this.follower?.ask();
    } else if (verdict.do === 'new_visitor') {
      if (current()) {
        this.newVisitor();
        if (again) this.refuse(sub, false);
        if (!again) { this.setPerson(sub, false); await store.put({ id: this.id('visitor'), link: { sub, token, again: true } }); }
      }
      if (again) this.trouble.identify = 'Dwell did not link the person who signed in.';
    } else if (verdict.do === 'drop' || verdict.do === 'fresh') {
      if (current()) { store.set('person', null); // Too old, and no login to ask yet: a page behind the bridge may still bring a fresh one.
 this.refuse(sub, because(answer, 'deleted'), verdict.do !== 'fresh' || this.follows); }
      this.trouble.identify = answer.status === 403 ? 'Dwell refused the sign-in token. A new one is needed.' : 'Dwell refused a sign-in.';
    } else return this.later(verdict, answer);
    await store.take(item.id);
  }

  private later(verdict: Verdict, answer: Answer) { this.wait.after(verdict, why(answer)); }
  private arrived(what: Request) { delete this.trouble[what]; this.wait.clear(); this.out.store.set('sent', String(this.now)); }

  /** The device clock at sending, in the sense of the clock that the event was recorded with. The server finds the age of an event from it. */
  private sentAt(row: Pick<Row, 'ts' | 'run' | 'forward'>): number {
    if (row.run !== this.run) return this.now;
    const real = Math.round(row.ts + this.out.clock.forward() - row.forward);
    return this.now > real && this.now - real < this.out.sleep ? this.now : real;
  }
  private sameAge(rows: Row[]): Row[] {
    const [first] = rows, at = first && this.sentAt(first);
    return rows.filter(row => Math.abs(this.sentAt(row) - at!) <= 1000);
  }

  /** Says whether a receipt came. */
  private async sendRows(rows: Row[], keepalive = false): Promise<boolean> {
    const at = this.sentAt(rows[0]!), latest = Math.max(...rows.map(row => row.ts));
    // Many events in one moment got times a little ahead, see keep().
    const batch = uuid(this.now), head = json({ batch, sent_at: latest - at < MOMENT ? Math.max(at, latest) : at, install: this.id('install'), platform: this.out.name });
    const answer = await this.post('/v1/batch', `${head.slice(0, -1)},"events":[${rows.map(row => row.text).join()}]}`, keepalive);
    return this.consent && this.received(rows, batch, answer);
  }

  private async received(rows: Row[], batch: string, answer: Answer): Promise<boolean> {
    const verdict = judge('batch', answer, batch);
    if (verdict.do === 'delete') {
      const { refused } = parse(answer.body) as { refused?: unknown }, bad = new Set(Array.isArray(refused) ? refused : []);
      await this.out.store.remove(rows.map(row => row.id), rows.reduce((n, row) => n + (bad.has(row.id) ? counts(row) : 0), 0));
      this.arrived('batch');
      this.limit = MAX_EVENTS;
      const visitor = this.out.store.get('visitor'), person = this.person();
      if (lists(answer, 'deleted_visitors', visitor)) { this.newVisitor(); if (person) this.refuse(person.sub, true); }
      // A choice that still waits is newer than this, and its own answer decides.
      else if (lists(answer, 'refused_visitors', visitor) && !this.out.store.get('choice')) this.refuseElsewhere();
      return true;
    }
    if (verdict.do === 'split' && rows.length > 1) this.limit = Math.floor(rows.length / 2);
    else this.later(verdict, answer);
    return false;
  }

  /** Says how many events were lost. Only after a receipt and while the app is in use, so it never makes a visit that did not happen. */
  private async report() {
    const { lost } = await this.out.store.waiting();
    if (lost.full + lost.refused + lost.invalid > 0) this.record('events_dropped', json(lost), lost);
  }

  /** The page may be gone in a moment: one request that outlives it, made without waiting for anything. Events stay stored until its answer, and repeats count once. */
  private sendLast() {
    // A choice that waits goes first.
    if (!this.server.base || !this.consent || this.wait.left() > 0 || this.out.store.get('choice')) return;
    const rows = this.sameAge(this.out.store.recent(MAX_LAST - ENVELOPE)).slice(0, this.limit);
    if (!rows.length) return;
    this.flying = new Set(rows.map(row => row.id));
    this.last = this.sendRows(rows, true).then(() => {}).finally(() => { this.flying.clear(); this.next(); });
  }

  async status(): Promise<Status> {
    const { store } = this.out, { consent } = this, [{ events, lost }, items] = await Promise.all([store.waiting(), store.items()]), sent = store.get('sent');
    const { address, batch, consent: choice, identify, feedback, login } = this.trouble, visitor = store.get('visitor'), memory = store.saved || this.out.off ? null : 'The storage cannot be used, or another process owns it. What waits is lost at the end.';
    return {
      consent, refusedElsewhere: !!store.get('elsewhere'), needsToken: items.some(i => i.id === visitor && 'link' in i && !!i.link.stale), waiting: events, messages: items.length + (store.get('choice') ? 1 : 0), dropped: lost, lastSent: sent === null ? null : Number(sent), problem: address ?? batch ?? choice ?? identify ?? feedback ?? memory ?? login ?? this.wait.why(), saved: store.saved,
    };
  }

  async flush() { this.wait.early(true); await this.last; await this.send(); }

  async close() {
    if (this.closed || this.out.off) return;
    this.setInUse(false);
    let stop = () => {};
    await Promise.race([this.flush(), new Promise<void>(end => { stop = this.out.clock.later(2000, end); })]);
    stop();
    this.closed = true;
    this.pauseSending(); this.stopTicking?.(); this.follower?.stop(); this.config.close(); this.cancel.abort();
    this.out.store.close();
  }
}
