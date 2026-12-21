// The client itself: who, when, and sending. Browser tabs and the Electron main process share all of it.
import { Config, type ControlOptions, type Controls, type Details } from './controls.ts';
import { type Platform, type Server, Wait, ask, why } from './platform.ts';
import { type Answer, type Kind, type Props, type Verdict, MAX_BATCH, MAX_EVENTS, MAX_LAST, address, goodEvent, goodFeedback, goodVersion, isGroup, json, judge, parse, subject, uuid } from './rules.ts';
import { type Item, type Lost, type Row, counts } from './store.ts';

export interface Options {
  /** Where Dwell runs, best a domain of your own. `https`, or `http` on the own computer. */
  url: string;
  /** Public. It says which app this is and cannot read anything. */
  appKey: string;
  /** The version of the app, for example "2.1.0". */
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

const MINUTE = 60_000, SESSION = 30 * MINUTE, SIGN = 4 * MINUTE, SOON = 30_000, MANY = 20, REQUEST_SECONDS = 30, ENVELOPE = 500, PAGE_CHANGE = 10_000;

export class Core implements Dwell {
  readonly config: Config;
  private out: Platform;
  private server: Server;
  private version: string;
  private wait: Wait;
  private run = uuid();
  private trouble: string | null = null;
  private inUse = false;
  /** Whether `app_opened` was recorded for the present use. */
  private opened = false;
  private left = false;
  private touched = 0;
  private resting = false;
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

  constructor(options: Options, out: Platform) {
    this.out = out;
    this.version = String(options.version);
    const to = address(options.url);
    this.server = { appKey: options.appKey, base: 'base' in to ? to.base : undefined };
    if ('wrong' in to) this.trouble = to.wrong;
    else if (!goodVersion(this.version)) this.trouble = 'The version of the app is longer than 50 characters, so Dwell refuses everything.';
    // A new key or address is not the one that has to wait, for example a day after a wrong key.
    const { store } = out, target = `${options.url} ${options.appKey}`;
    if (store.get('target') !== target) for (const [key, value] of [['wait', null], ['config.wait', null], ['target', target]] as const) store.set(key, value);
    this.wait = new Wait(out, 'wait');
    this.config = new Config(out, this.server, options.controls ?? {}, () => ({ install: this.id('install'), platform: out.name, version: this.version, ...out.about() }), () => this.using());
    if (out.off) return;
    if (!out.pages) this.wait.early();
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
  private session(): { id: string; last: number } | null {
    const s = parse(this.out.store.get('session')) as { id: string; last: number } | null;
    return s && Math.abs(this.now - s.last) < SESSION ? s : null;
  }

  setConsent(analytics: boolean) {
    this.out.store.set('consent', analytics === true ? '1' : '0');
    this.consentChanged();
  }
  /** Also called when another tab changed it. */
  consentChanged() {
    if (this.consent) { if (this.inUse && !this.opened) this.record('app_opened'); this.tick(); return; }
    this.cancel.abort(); this.cancel = new AbortController();
    this.opened = false;
    this.out.store.set('session', null);
    if (!this.person()?.done) this.out.store.set('person', null);
    void this.out.store.forget();
  }

  identify(token: string) {
    if (!this.consent) return;
    const sub = subject(token), person = this.person();
    if (!sub) { this.trouble = 'The token does not say who signed in.'; return; }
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
    const text = goodEvent(name, this.version, props);
    if (text !== null) return this.record(name, text);
    this.trouble = `The event "${String(name).slice(0, 100)}" was not kept. A name has 1 to 100 letters, and the properties are one object of at most 8 KB.`;
    void this.out.store.lose(1);
  }

  /** The library's own events never start a visit, apart from `app_opened`. */
  private record(name: string, props = '{}', reported?: Lost) {
    if (!this.consent) return;
    let session = this.session();
    if (!session) {
      if (name === 'app_closed' || name === 'events_dropped') return;
      session = { id: uuid(), last: 0 };
      if (name === 'app_active') name = 'app_opened';
      else if (name !== 'app_opened') this.keep('app_opened', '{}', session.id);
      this.opened = this.inUse || !this.left;
    }
    if (name === 'app_opened') this.opened = this.inUse || !this.left;
    this.keep(name, props, session.id, reported);
  }

  private keep(name: string, props: string, session: string, reported?: Lost) {
    const { store, clock } = this.out, ts = this.now, id = uuid(ts);
    const text = `${json({ event_id: id, ts, visitor: this.id('visitor'), session, name, version: this.version }).slice(0, -1)},"props":${props}}`;
    store.set('session', json({ id: session, last: ts }));
    void store.add({ id, name, ts, forward: clock.forward(), run: this.run, text, size: new TextEncoder().encode(text).length }, reported)
      .then(waiting => waiting >= MANY ? this.send() : this.soon());
  }

  feedback(kind: Kind, score: number | null, message = ''): boolean {
    if (!goodVersion(this.version) || !goodFeedback(kind, score, message)) return false;
    if (!this.out.off) void this.out.store.put({ id: uuid(this.now), feedback: { version: this.version, kind, score: score ?? null, message } }).then(() => this.send());
    return true;
  }

  setDetails(details: Details) { this.config.setDetails(details); }

  // In use

  private using() { return this.inUse && this.now - this.touched < this.out.idle; }

  setInUse(inUse: boolean) {
    if (this.out.off || this.closed) return;
    if (inUse === true) {
      this.touched = this.now;
      if (this.inUse) return;
      const { store, pages } = this.out, first = !this.left;
      this.inUse = true;
      // The page before this one closed a moment ago: another page of the same website is not a new opening.
      if (pages && first && this.session() && Math.abs(this.now - Number(store.get('closed'))) < PAGE_CHANGE) this.opened = this.consent;
      if (!this.opened) this.record('app_opened');
      this.tick();
      if (!first) this.wake(); else if (!pages) this.config.plan();
    } else if (this.inUse) {
      if (this.opened) { this.record('app_closed'); this.out.store.set('closed', String(this.now)); }
      this.inUse = this.opened = false; this.left = true;
      this.sendLast();
      void this.last.then(() => this.send());
    }
  }

  /** Somebody moved, typed or touched. */
  touch() {
    this.touched = this.now;
    if (this.resting) { this.tick(); this.config.plan(); }
  }

  /** The network returned or the app came to the front. */
  wake() { if (this.closed) return; this.wait.early(); this.config.early(); void this.sendWaiting(); }

  /** A sign of life every 4 minutes. Without it, reading for 10 minutes would count as nothing. */
  private tick() {
    this.stopTicking?.();
    this.resting = this.inUse && !this.using();
    if (!this.using() || this.closed) return;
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
    }).catch(() => { /* a lock that the browser took away: the next timer tries again */ }).finally(() => { this.running = undefined; this.next(); });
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
      await this.sendRows(rows);
      if (this.consent) await this.report();
    }
  }

  private post(path: string, body: string, keepalive = false) { return ask(this.out, this.server, path, body, REQUEST_SECONDS, { keepalive, signal: path === '/v1/feedback' ? undefined : this.cancel.signal }); }

  private async sendItem(item: Item) {
    const { store } = this.out, install = this.id('install'), platform = this.out.name;
    if ('feedback' in item) {
      const answer = await this.post('/v1/feedback', json({ id: item.id, install, platform, ...item.feedback })), verdict = judge('feedback', answer, item.id);
      if (this.closed) return;
      if (verdict.do === 'delete') this.arrived();
      else if (verdict.do === 'drop') this.trouble = 'Dwell refused a feedback.';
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
    if (verdict.do === 'delete') { this.arrived(); this.trouble = null; if (current()) this.setPerson(sub, true); }
    else if (verdict.do === 'new_visitor') {
      if (current()) {
        this.reset();
        if (!again) { this.setPerson(sub, false); await store.put({ id: this.id('visitor'), link: { sub, token, again: true } }); }
      }
      if (again) this.trouble = 'Dwell did not link the person who signed in.';
    } else if (verdict.do === 'drop') {
      if (current()) store.set('person', null);
      this.trouble = answer.status === 403 ? 'Dwell refused the sign-in token. Get a new one and call identify again.' : 'Dwell refused a sign-in.';
    } else return this.later(verdict, answer);
    await store.take(item.id);
  }

  private later(verdict: Verdict, answer: Answer) { this.trouble = null; this.wait.after(verdict, why(answer)); }
  private arrived() { this.wait.clear(); this.out.store.set('sent', String(this.now)); }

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

  private async sendRows(rows: Row[], keepalive = false) {
    const batch = uuid(this.now), head = json({ batch, sent_at: this.sentAt(rows[0]!), install: this.id('install'), platform: this.out.name });
    const answer = await this.post('/v1/batch', `${head.slice(0, -1)},"events":[${rows.map(row => row.text).join()}]}`, keepalive);
    if (this.consent) await this.received(rows, batch, answer);
  }

  private async received(rows: Row[], batch: string, answer: Answer) {
    const verdict = judge('batch', answer, batch);
    if (verdict.do === 'delete') {
      const { refused } = parse(answer.body) as { refused?: unknown }, bad = new Set(Array.isArray(refused) ? refused : []);
      await this.out.store.remove(rows.map(row => row.id), rows.reduce((n, row) => n + (bad.has(row.id) ? counts(row) : 0), 0));
      this.arrived();
      this.limit = MAX_EVENTS;
    } else if (verdict.do === 'split' && rows.length > 1) this.limit = Math.floor(rows.length / 2);
    else this.later(verdict, answer);
  }

  /** Says how many events were lost, once something can arrive again. */
  private async report() {
    if (this.wait.left() > 0) return;
    const { lost } = await this.out.store.waiting();
    if (lost.full + lost.refused + lost.invalid > 0) this.record('events_dropped', json(lost), lost);
  }

  /** The page may be gone in a moment: one request that outlives it, made without waiting for anything. Events stay stored until its answer, and repeats count once. */
  private sendLast() {
    if (!this.server.base || !this.consent || this.wait.left() > 0) return;
    const rows = this.sameAge(this.out.store.recent(MAX_LAST - ENVELOPE)).slice(0, this.limit);
    if (!rows.length) return;
    this.flying = new Set(rows.map(row => row.id));
    this.last = this.sendRows(rows, true).finally(() => { this.flying.clear(); this.next(); });
  }

  async status(): Promise<Status> {
    const { store } = this.out, [{ events, lost }, items] = await Promise.all([store.waiting(), store.items()]), sent = store.get('sent');
    const memory = store.saved || this.out.off ? null : 'The storage cannot be used, or another process owns it. What waits is lost at the end.';
    return { consent: this.consent, waiting: events, messages: items.length, dropped: lost, lastSent: sent === null ? null : Number(sent), problem: this.trouble ?? memory ?? this.wait.why(), saved: store.saved };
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
