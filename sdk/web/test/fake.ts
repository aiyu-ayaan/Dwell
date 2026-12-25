// A clock that only moves when a test moves it, and a server that answers what a test wants.
import { test as limited } from 'node:test';
import { createDwell, type NodeOptions, type NodeDwell } from '../src/node.ts';
import { type Clock, type Platform } from '../src/platform.ts';
import { type Values } from '../src/rules.ts';
import { MemoryStore, type Store } from '../src/store.ts';

/** With a time limit: a library that waits or sends without end fails its test. The clock is not real, so each one takes far less than a second. */
export const test = (name: string, run: () => unknown) => void limited(name, { timeout: 5_000 }, async () => { await run(); });

export const START = Date.UTC(2026, 11, 1, 9), SECOND = 1000, MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;

/** Lets everything run that waits for a promise, also file and lock work. */
export async function settle() { for (let i = 0; i < 5; i++) await new Promise(done => setImmediate(done)); }

export class FakeClock implements Clock {
  time = START;
  private passed = 0;
  private timers = new Set<{ at: number; run: () => void }>();
  now = () => this.time;
  forward = () => this.passed;
  later = (ms: number, run: () => void) => {
    const timer = { at: this.passed + ms, run };
    this.timers.add(timer);
    return () => void this.timers.delete(timer);
  };
  /** Every timer runs at its exact time. */
  async go(ms: number) {
    const end = this.passed + ms;
    for (let runs = 0; ; runs++) {
      if (runs > 20_000) throw new Error('The library sets timers without end.');
      await settle();
      const next = [...this.timers].filter(t => t.at <= end).sort((a, b) => a.at - b.at)[0];
      if (!next) break;
      this.step(Math.max(0, next.at - this.passed));
      this.timers.delete(next);
      next.run();
    }
    this.step(end - this.passed);
    await settle();
  }
  private step(ms: number) { this.passed += ms; this.time += ms; }
  /** The computer sleeps: the device clock goes on, the timers and the forward clock of a browser do not. */
  sleep(ms: number) { this.time += ms; }
}

export interface Sent { event_id: string; ts: number; visitor: string; session: string; name: string; version: string; props: Values }
export interface Asked { path: string; body: any; headers: Headers; at: number; keepalive: boolean; signal: AbortSignal } // any: a test reads whatever the request holds
export interface Reply { status: number; body?: string; headers?: Record<string, string> }

export const receipt = (body: any): Reply => ({ status: 200, body: JSON.stringify({ batch: body.batch, accepted: body.events.length, refused: [] }) }); // any: as above

/** Works like Dwell: keeps events by ID, so repeats count once. `answer` takes its place, and `down` cuts it off. */
export class FakeServer {
  asked: Asked[] = [];
  events = new Map<string, Sent>();
  corrected = new Map<string, number>();
  links: string[] = [];
  feedback = new Map<string, unknown>();
  values: Values = {};
  down = false;
  answer?: (a: Asked) => Reply | 'cut' | undefined | Promise<Reply | 'cut' | undefined>;
  /** The real time, when the device's clock is wrong. */
  real?: () => number;
  private clock: Clock;
  private requests = 0;
  constructor(clock: Clock) { this.clock = clock; }

  of(path: string) { return this.asked.filter(a => a.path === path); }
  names() { return [...this.events.values()].map(e => e.name); }

  fetch = (async (url: string | URL | Request, init: RequestInit = {}) => {
    // A library that sends without end gets no answer any more, so its test fails instead of running for ever. No time limit ends a loop of promises.
    if (++this.requests > 5000) return new Promise(() => {});
    const path = /\/v1\/.*/.exec(new URL(String(url)).pathname)![0], a: Asked = { path, body: JSON.parse(String(init.body)), headers: new Headers(init.headers), at: this.clock.now(), keepalive: !!init.keepalive, signal: init.signal! };
    this.asked.push(a);
    if (this.down) throw new TypeError('fetch failed');
    const special = await this.answer?.(a);
    if (init.signal?.aborted) throw new DOMException('stopped', 'AbortError');
    if (special === 'cut') { this.save(a); throw new TypeError('connection reset'); }
    const { status, body, headers } = special ?? this.save(a);
    return new Response([204, 304].includes(status) ? null : body ?? '', { status, headers });
  }) as typeof fetch;

  private save({ path, body, headers }: Asked): Reply {
    if (path === '/v1/batch') {
      for (const e of body.events as Sent[]) if (!this.events.has(e.event_id)) {
        this.events.set(e.event_id, e);
        this.corrected.set(e.event_id, (this.real ?? this.clock.now)() - (body.sent_at - e.ts));
      }
      return receipt(body);
    }
    if (path === '/v1/consent') return { status: 200, body: JSON.stringify({ install: body.install, refused_purposes: [] }) };
    if (path === '/v1/identify') { this.links.push(body.visitor); return { status: 200, body: JSON.stringify({ visitor: body.visitor }) }; }
    if (path === '/v1/feedback') { this.feedback.set(body.id, body); return { status: 200, body: JSON.stringify({ id: body.id }) }; }
    const etag = JSON.stringify(JSON.stringify(this.values).length + JSON.stringify(this.values).replace(/"/g, ''));
    return headers.get('if-none-match') === etag ? { status: 304 } : { status: 200, headers: { etag }, body: JSON.stringify({ values: this.values }) };
  }
}

export interface World { clock: FakeClock; server: FakeServer; store: Store; dwell: NodeDwell; again(more?: Partial<NodeOptions>, inside?: Partial<Platform>): NodeDwell }

/** A client in this small world. `again` is a restart of the app with the same storage. */
export function world(more: Partial<NodeOptions> = {}, inside: Partial<Platform> = {}): World {
  const clock = new FakeClock(), server = new FakeServer(clock), store = inside.store ?? Object.assign(new MemoryStore(50_000_000), { saved: true });
  const again: World['again'] = (m = {}, i = {}) => createDwell({ folder: '', url: 'https://dwell.example', appKey: 'app_test', version: '1.0.0', ...more, ...m }, { clock, store, fetch: server.fetch, random: () => 0, ...inside, ...i });
  return { clock, server, store, dwell: again(), again };
}

export const token = (sub: unknown) => `e30.${Buffer.from(JSON.stringify({ sub, exp: 4_000_000_000 })).toString('base64url')}.c2ln`;
