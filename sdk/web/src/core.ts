// The client itself: who, when, and sending. Browser tabs and the Electron main process share all of it.
import { Config, type ControlOptions, type Controls, type Details } from './controls.ts';
import { type Platform, type Server, Wait, ask, why } from './platform.ts';
import { type Answer, type Kind, type Props, type Request, type Verdict, MAX_BATCH, MAX_EVENTS, MAX_LAST, address, goodEvent, goodFeedback, goodVersion, isGroup, json, judge, parse, subject, uuid } from './rules.ts';
import { type Item, type Lost, type Row, counts } from './store.ts';

export interface Options {
  /** Where Dwell runs, best a domain of your own. `https`, or `http` on the own computer. */
  url: string;
  /** Public. It says which app this is and cannot read anything. */
  appKey: string;
  /** The version of the app, for example "2.1.0". At most 50 letters, the rest is cut off. */
  version: string;
  controls?: ControlOptions;
}

export interface Status {
  consent: boolean;
  /** Events that wait on the device. */
  waiting: number;
  /** Sign-in links and feedback that wait on the device. */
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
  /** Before the first `true` no event is kept or sent. `false` deletes what waits. The answer is remembered. */
  setConsent(analytics: boolean): void;
  track(name: string, props?: Props): void;
  /** After a sign-in, with a token from your backend. Can be called at each start. Does nothing without consent. */
  identify(token: string): void;
  /** At sign-out. */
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

const MINUTE = 60_000, SESSION = 30 * MINUTE, SIGN = 4 * MINUTE, SOON = 30_000, MANY = 20, REQUEST_SECONDS = 30, ENVELOPE = 500, MOMENT = 10_000;

export class Core implements Dwell {
  readonly config: Config;
  private out: Platform;
  private server: Server;
  private version: string;
  private wait: Wait;
  private run = uuid();
  /** What went wrong, by the kind of request, until the same thing works again. */
  private trouble: Partial<Record<Request | 'address', string>> = {};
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
    if (out.off) return;
    if (!out.pages) this.wait.early();
    if (store.get('consent') === '0') void store.forget(); // an end in the middle of a refusal
    this.config.plan();
    void this.sendWaiting();
  }

  // Who

  private get now() { return this.out.clock.now(); }
  private get consent() { return !this.out.off && !this.closed && this.out.store.get('consent') === '1'; }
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
    this.out.store.set('consent', analytics === true ? '1' : '0');
    this.consentChanged();
  }
  /** Also called when another tab changed it. */
  consentChanged() {
    if (this.consent) { if (this.inUse) this.open(); this.tick(); return; }
    this.cancel.abort(); this.cancel = new AbortController();
    this.opened = false;
    this.out.store.set('session', null);
    if (!this.person()?.done) this.out.store.set('person', null);
    void this.out.store.forget();
  }

  identify(token: string) {
    if (!this.consent) return;
    const sub = subject(token), person = this.person();
    if (!sub) { this.trouble.identify = 'The token does not say who signed in.'; return; }
    delete this.trouble.identify;
    if (person?.sub === sub && person.done) return;
    if (person && person.sub !== sub) this.reset();
    this.setPerson(sub, false);
    void this.out.store.put({ id: this.id('visitor'), link: { sub, token, again: false } }).then(() => this.send());
  }

  /** The next event gives the new visitor and session their IDs, so somebody who only signs out is not a new person. */
  reset() { for (const key of ['visitor', 'session', 'person']) this.out.store.set(key, null); }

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
    if (!this.out.off) void this.out.store.put({ id: uuid(this.now), feedback: { version: this.version, kind, score: score ?? null, message } }).then(() => this.send());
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
    this.tick(); this.config.plan();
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
    if ((await store.waiting()).events || (await store.items()).length) await this.send();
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
    if (left > 0) { this.pauseSending(); this.soon(left); } else if (this.again) this.soon(0);
  }

  private async round() {
    const { store } = this.out;
    while (this.server.base && !this.closed && this.wait.left() <= 0) {
      const item = (await store.items())[0];
      if (item) { await this.sendItem(item); continue; }
      if (!this.consent) return;
      const rows = this.sameAge((await store.first(this.limit, MAX_BATCH - ENVELOPE)).filter(row => !this.flying.has(row.id)));
      if (!rows.length || !this.consent) return;
      if (await this.sendRows(rows) && this.inUse && this.consent) await this.report();
    }
  }

  private post(path: string, body: string, keepalive = false) { return ask(this.out, this.server, path, body, REQUEST_SECONDS, { keepalive, signal: path === '/v1/feedback' ? undefined : this.cancel.signal }); }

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
    if (verdict.do === 'delete') { this.arrived('identify'); if (current()) this.setPerson(sub, true); }
    else if (verdict.do === 'new_visitor') {
      if (current()) {
        this.reset();
        if (!again) { this.setPerson(sub, false); await store.put({ id: this.id('visitor'), link: { sub, token, again: true } }); }
      }
      if (again) this.trouble.identify = 'Dwell did not link the person who signed in.';
    } else if (verdict.do === 'drop') {
      if (current()) store.set('person', null);
      this.trouble.identify = answer.status === 403 ? 'Dwell refused the sign-in token. Get a new one and call identify again.' : 'Dwell refused a sign-in.';
    } else return this.later(verdict, answer);
    await store.take(item.id);
  }

  private later(verdict: Verdict, answer: Answer) { this.wait.after(verdict, why(answer)); }
  private arrived(what: Request) { delete this.trouble[what]; this.wait.clear(); this.out.store.set('sent', String(this.now)); }

  /** The device clock at sending, in the sense of the clock that the event was recorded with. The server finds the age of an event from it. */
  private sentAt(row: Row): number {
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
    if (!this.server.base || !this.consent || this.wait.left() > 0) return;
    const rows = this.sameAge(this.out.store.recent(MAX_LAST - ENVELOPE)).slice(0, this.limit);
    if (!rows.length) return;
    this.flying = new Set(rows.map(row => row.id));
    this.last = this.sendRows(rows, true).then(() => {}).finally(() => { this.flying.clear(); this.next(); });
  }

  async status(): Promise<Status> {
    const { store } = this.out, { consent } = this, [{ events, lost }, items] = await Promise.all([store.waiting(), store.items()]), sent = store.get('sent');
    const { address, batch, identify, feedback } = this.trouble, memory = store.saved || this.out.off ? null : 'The storage cannot be used, or another process owns it. What waits is lost at the end.';
    return { consent, waiting: events, messages: items.length, dropped: lost, lastSent: sent === null ? null : Number(sent), problem: address ?? batch ?? identify ?? feedback ?? memory ?? this.wait.why(), saved: store.saved };
  }

  async flush() { this.wait.early(true); await this.last; await this.send(); }

  async close() {
    if (this.closed || this.out.off) return;
    this.setInUse(false);
    let stop = () => {};
    await Promise.race([this.flush(), new Promise<void>(end => { stop = this.out.clock.later(2000, end); })]);
    stop();
    this.closed = true;
    this.pauseSending(); this.stopTicking?.(); this.config.close(); this.cancel.abort();
    this.out.store.close();
  }
}
