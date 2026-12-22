// Remote controls: reading values, and asking the server for them.
import { type Platform, type Server, Wait, ask, why } from './platform.ts';
import { type Values, isGroup, json, judge, parse } from './rules.ts';

export type Refreshed = 'changed' | 'same' | 'waiting' | 'failed';
export type Details = Record<string, string | number | boolean>;
export interface ConfigInfo {
  /** When the server last answered, in milliseconds since 1970. */
  lastAnswer: number | null;
  problem: string | null;
  /** New values have arrived and wait for `apply()` or the next start. */
  waiting: boolean;
}
export interface ControlOptions {
  /** The values built into the app. A default given in a read comes first. */
  defaults?: Values;
  /** How often to ask while the app is in use. At least 60, or 10 with `debug`. Starts as 900. */
  refreshSeconds?: number;
  /** For one request, 1 to 30. Starts as 10. */
  timeoutSeconds?: number;
  /** `next_start`: new values wait for the next start or `apply()`. `at_once`: they count when they arrive. Starts as `next_start`. */
  apply?: 'next_start' | 'at_once';
  /** What the app knows about itself, for lines of controls. */
  details?: Details;
  debug?: boolean;
}

/** The same for an app and for a page behind the bridge. */
export interface Controls {
  bool(key: string, fallback?: boolean): boolean;
  text(key: string, fallback?: string): string;
  number(key: string, fallback?: number): number;
  wholeNumber(key: string, fallback?: number): number;
  json<T = unknown>(key: string, fallback?: T): T;
  /** The values that count now, over `defaults`. */
  all(): Values;
  source(key: string): 'server' | 'default' | 'none';
  /** Asks now, at most once in 10 seconds. Never throws. */
  refresh(): Promise<Refreshed>;
  /** Newly arrived values count from now on. Says whether a value changed. */
  apply(): Promise<boolean>;
  /** Told which keys changed when new values start to count. Gives a way to stop listening. */
  onChange(listener: (keys: string[]) => void): () => void;
  info(): ConfigInfo;
}

const differing = (a: Values, b: Values) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter(key => json([a[key]]) !== json([b[key]]));

export class Reads {
  protected values: Values = {};
  protected defaults: Values = {};
  private listeners = new Set<(keys: string[]) => void>();

  private read<T>(key: string, fits: (value: unknown) => boolean, fallback: T | undefined, empty: T): T {
    if (Object.hasOwn(this.values, key) && fits(this.values[key])) return this.values[key] as T;
    if (fallback !== undefined) return fallback;
    return Object.hasOwn(this.defaults, key) && fits(this.defaults[key]) ? this.defaults[key] as T : empty;
  }
  bool(key: string, fallback?: boolean) { return this.read(key, v => typeof v === 'boolean', fallback, false); }
  text(key: string, fallback?: string) { return this.read(key, v => typeof v === 'string', fallback, ''); }
  number(key: string, fallback?: number) { return this.read(key, v => typeof v === 'number', fallback, 0); }
  wholeNumber(key: string, fallback?: number) { return this.read(key, Number.isInteger, fallback, 0); }
  json<T = unknown>(key: string, fallback?: T): T { return this.read(key, () => true, fallback, null as T); }
  all(): Values { return { ...this.defaults, ...this.values }; }
  source(key: string) { return Object.hasOwn(this.values, key) ? 'server' : Object.hasOwn(this.defaults, key) ? 'default' : 'none'; }
  onChange(listener: (keys: string[]) => void) { this.listeners.add(listener); return () => void this.listeners.delete(listener); }

  /** New values start to count. */
  protected take(values: Values, defaults = this.defaults): boolean {
    const before = this.all();
    this.values = values; this.defaults = defaults;
    const keys = differing(before, this.all());
    if (keys.length) for (const listener of this.listeners) try { listener(keys); } catch (error) { console.error(error); }
    return keys.length > 0;
  }
}

export const goodDetails = (details: unknown): Details => Object.fromEntries(Object.entries(isGroup(details) ? details : {}).filter((d): d is [string, string | number | boolean] => ['string', 'boolean'].includes(typeof d[1]) || Number.isFinite(d[1])).slice(0, 100));

const within = (value: number | undefined, start: number, low: number, high: number) => Math.min(Math.max(Number.isFinite(value) ? value! : start, low), high) * 1000;

export class Config extends Reads implements Controls {
  private out: Platform;
  private server: Server;
  private wait: Wait;
  private who: () => object;
  private inUse: () => boolean;
  private atOnce: boolean;
  private every: number;
  private timeout: number;
  private details: Details = {};
  /** An answer is missing: at the start, after a failure and after a change of the details. */
  private missing = true;
  private asked = -Infinity;
  private asking?: Promise<Refreshed>;
  private stop?: () => void;

  constructor(out: Platform, server: Server, options: ControlOptions, who: () => object, inUse: () => boolean) {
    super();
    this.out = out; this.server = server; this.who = who; this.inUse = inUse;
    this.wait = new Wait(out, 'config.wait');
    this.defaults = isGroup(options.defaults) ? options.defaults : {};
    this.atOnce = options.apply === 'at_once';
    this.every = within(options.refreshSeconds, 900, options.debug ? 10 : 60, 86_400);
    this.timeout = within(options.timeoutSeconds, 10, 1, 30);
    this.setDetails(options.details);
    this.values = this.saved()?.values ?? {};
  }

  private saved(): { values: Values; etag: string | null; at: number } | null {
    const s = parse(this.out.store.get('config'));
    return isGroup(s) && isGroup(s.values) ? s as { values: Values; etag: string | null; at: number } : null;
  }

  setDetails(details: unknown) {
    const good = goodDetails(details);
    if (!differing(good, this.details).length) return;
    this.details = good;
    this.again();
  }
  again() { this.missing = true; this.plan(); }
  /** The network returned or the app came to the front. */
  early() { this.wait.early(); this.plan(); }

  /** Sets the timer for the next question. When it ends while nobody uses the app, the next use asks. */
  plan() {
    this.stop?.();
    if (this.out.off || !this.server.base) return;
    const due = this.asked + (this.missing ? 10_000 : this.every) - this.out.clock.now();
    this.stop = this.out.clock.later(Math.max(0, this.wait.left(), Math.min(due, this.every)), () => { if (this.missing || this.inUse()) void this.ask(); });
  }
  close() { this.stop?.(); this.server = { appKey: '' }; }

  refresh(): Promise<Refreshed> {
    if (this.out.off || !this.server.base) return Promise.resolve('failed');
    if (this.asking) return this.asking;
    if (this.wait.asked() || Math.abs(this.out.clock.now() - this.asked) < 10_000) return Promise.resolve('waiting');
    return this.ask();
  }
  private ask() { return this.asking ??= this.request().finally(() => { this.asking = undefined; this.plan(); }); }

  private async request(): Promise<Refreshed> {
    const { store, clock } = this.out, old = this.saved();
    this.asked = clock.now(); this.missing = false;
    const answer = await ask(this.out, this.server, '/v1/config', json({ ...this.who(), details: this.details }), this.timeout / 1000, { etag: old?.etag });
    const verdict = judge('config', answer);
    if (verdict.do !== 'save' && !(verdict.do === 'keep' && old)) {
      this.wait.after(verdict, why(answer)); this.missing = true;
      return 'failed';
    }
    this.wait.clear();
    const values = verdict.do === 'save' ? (JSON.parse(answer.body) as { values: Values }).values : old!.values;
    store.set('config', json({ values, etag: verdict.do === 'save' ? answer.etag ?? null : old!.etag, at: clock.now() }));
    if (this.atOnce) this.take(values); // also after "nothing changed": another tab may have saved them
    return differing(old?.values ?? {}, values).length ? 'changed' : 'same';
  }

  /** For a page behind the bridge. */
  snapshot() { return { values: this.values, defaults: this.defaults, info: this.info() }; }
  async apply() { return this.take(this.saved()?.values ?? {}); }
  info(): ConfigInfo {
    const saved = this.saved();
    return { lastAnswer: saved?.at ?? null, problem: this.wait.why(), waiting: !!saved && differing(saved.values, this.values).length > 0 };
  }
}
