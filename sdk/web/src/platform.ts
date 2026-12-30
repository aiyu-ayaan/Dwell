// What differs between a browser tab and the Electron main process, and the parts that both need for a request.
import { type Answer, type Verdict, MAX_ANSWER, isGroup, json, parse, pause } from './rules.ts';
import { type Store } from './store.ts';

export interface Clock {
  now(): number;
  /** Milliseconds on a clock that nobody can set. */
  forward(): number;
  /** Runs once, later. Gives a way to stop it. */
  later(ms: number, run: () => void): () => void;
}

export interface Platform {
  name: 'web' | 'desktop';
  store: Store;
  clock: Clock;
  fetch: typeof fetch;
  random(): number;
  /** Runs only while no other tab does the same: sending, or looking who is signed in. */
  alone(run: () => Promise<void>, what?: string): Promise<void>;
  about(): { language?: string; system?: string; system_version?: string };
  /** The browser and its main version. Only feedback says it. */
  device?(): string | undefined;
  /** A website starts again with each page. That neither ends a waiting time nor opens the app again. */
  pages: boolean;
  /** Milliseconds without input after which nobody uses the app. */
  idle: number;
  /** The forward clock of browsers can stand still while the computer sleeps. A jump of up to this many milliseconds counts as sleep, a longer one as a corrected clock. */
  sleep: number;
  /** No network and no memory, for a page that is made on a server. */
  off?: boolean;
}

export const clock: Clock = {
  now: () => Date.now(),
  forward: () => performance.now(),
  later(ms, run) {
    const timer: unknown = setTimeout(run, ms);
    if (typeof timer === 'object') (timer as { unref(): void }).unref(); // Node: a waiting event does not keep the process alive
    return () => clearTimeout(timer as number);
  },
};

export interface Server { base?: string; appKey: string }

/** One request. Never throws. Anything that is not a complete answer has the status 0. */
export async function ask({ clock, fetch }: Platform, server: Server, path: string, body: string, seconds: number, more: { etag?: string | null; keepalive?: boolean; signal?: AbortSignal } = {}): Promise<Answer> {
  const end = new AbortController(), stop = clock.later(seconds * 1000, () => end.abort()), cancel = () => end.abort();
  more.signal?.addEventListener('abort', cancel);
  try {
    const answer = await fetch(server.base + path, {
      method: 'POST', body, keepalive: more.keepalive ?? false, signal: end.signal, redirect: 'manual', credentials: 'omit', cache: 'no-store', referrerPolicy: 'no-referrer',
      headers: { 'content-type': 'application/json', 'x-app-key': server.appKey, ...more.etag ? { 'if-none-match': more.etag } : {} },
    });
    const text = new TextDecoder();
    let whole = '', size = 0;
    for (const reader = answer.body?.getReader(); reader;) {
      const { done, value } = await reader.read();
      if (done) break;
      if ((size += value.length) > MAX_ANSWER) { end.abort(); return { status: 0, body: '' }; }
      whole += text.decode(value, { stream: true });
    }
    return { status: answer.status, body: whole + text.decode(), retryAfter: answer.headers.get('retry-after'), etag: answer.headers.get('etag') };
  } catch { return { status: 0, body: '' }; } finally { stop(); more.signal?.removeEventListener('abort', cancel); }
}

export const why = ({ status }: Answer) => status === 0 ? 'Dwell cannot be reached.' : status === 200 ? 'Something other than Dwell answered, for example the login page of a network.'
  : status === 401 || status === 403 ? 'The app key is wrong or switched off.' : `Dwell answered with ${status}.`;

/** `asked` is a time that the server gave. Only that one never ends early. */
interface Pause { from: number; until: number; failures: number; asked: boolean; why: string }

/** The time until the next try. It is kept, because each click on a website starts the library again. */
export class Wait {
  private out: Platform;
  private key: string;
  constructor(out: Platform, key: string) { this.out = out; this.key = key; }

  private get(): Pause | null { const p = parse(this.out.store.get(this.key)); return isGroup(p) ? p as unknown as Pause : null; }
  private set(p: Pause | null) { this.out.store.set(this.key, p && json(p)); }
  /** Milliseconds. A clock that was set back must not make this longer. */
  left(): number { const p = this.get(), now = this.out.clock.now(); return p && now >= p.from - 60_000 ? Math.max(0, p.until - now) : 0; }
  asked(): boolean { return this.left() > 0 && !!this.get()?.asked; }
  why(): string | null { return this.get()?.why ?? null; }
  after(verdict: Verdict, why: string) {
    const from = this.out.clock.now(), failures = verdict.do === 'wait' ? this.get()?.failures ?? 0 : (this.get()?.failures ?? 0) + 1;
    this.set({ from, until: from + pause(verdict, failures, this.out.random()) * 1000, failures, asked: verdict.do === 'wait', why });
  }
  clear() { this.set(null); }
  /** The network returned, or somebody opened the app or asked for it. */
  early(keepFailures = false) { const p = this.get(); if (p && !this.asked()) this.set({ ...p, until: 0, failures: keepFailures ? p.failures : 0 }); }
}
