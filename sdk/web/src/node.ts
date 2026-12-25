// The client for the Electron main process. Everything is kept in one file that is only written at its end.
import { appendFileSync, closeSync, existsSync, fsyncSync, mkdirSync, openSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { Agent, request } from 'node:http';
import { platform, release, uptime } from 'node:os';
import { join } from 'node:path';
import { Readable } from 'node:stream';
import { crc32 } from 'node:zlib';
import { Core, type Dwell, type Options } from './core.ts';
import { type Platform, clock } from './platform.ts';
import { type Kind, type Props, type Values, isGroup, parse } from './rules.ts';
import { type Details } from './controls.ts';
import { type Change, type Row, MemoryStore, nothingLost } from './store.ts';

export type * from './core.ts';
export type * from './controls.ts';
export type { Login, SignedIn } from './login.ts';
export type { Kind, Props, Values } from './rules.ts';

const MAX = 50_000_000, GARBAGE = 1_000_000, BEAT = 30_000, STALE = 120_000;
const line = (change: Change) => { const text = JSON.stringify(change); return `${crc32(text).toString(16).padStart(8, '0')} ${text}\n`; };
const whole = (part: string) => part.length > 9 && part.slice(0, 8) === crc32(part.slice(9)).toString(16).padStart(8, '0');

function writeNow(path: string, text: string) {
  const file = openSync(path, 'w', 0o600);
  try { writeFileSync(file, text); fsyncSync(file); } finally { closeSync(file); }
}

/** Each line is one change with its checksum. A line that a crash cut off is ignored. */
// shortcut: the queue is also in memory, up to 50 MB; read it from the file in parts when an app reaches that.
export class FileStore extends MemoryStore {
  private file: string;
  private lock: string;
  /** Is there while consent is refused. A second process cannot write to the log, but it can make this. */
  private refused: string;
  /** Is there when a second process took the refusal back. The owner still has to delete what waited before it. */
  private before: string;
  private written = 0;
  private compactAt = 0;
  private beat?: NodeJS.Timeout;

  constructor(folder: string, max = MAX) {
    super(max);
    this.file = join(String(folder), 'dwell.log'); this.lock = join(String(folder), 'dwell.lock'); this.refused = join(String(folder), 'dwell.refused'); this.before = join(String(folder), 'dwell.refused.before');
    try {
      mkdirSync(folder, { recursive: true, mode: 0o700 });
      this.saved = this.own();
      this.load();
      // Another process owns the folder: the same install, but its queue is not ours.
      if (!this.saved) { this.rows.clear(); this.list.clear(); this.lost = nothingLost(); return; }
      this.compact();
      this.beat = setInterval(() => { try { utimesSync(this.lock, new Date(), new Date()); } catch { /* the next start only waits longer */ } }, BEAT);
      this.beat.unref();
    } catch { this.saved = false; }
  }

  /** The file names the process that owns the folder. After a crash its process is gone, or the time of the file is old. */
  private own(): boolean {
    for (let attempt = 0; attempt < 2; attempt++) {
      try { writeFileSync(this.lock, String(process.pid), { flag: 'wx', mode: 0o600 }); return true; } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error;
        try { if (Date.now() - statSync(this.lock).mtimeMs < STALE && alive(Number(readFileSync(this.lock, 'utf8')))) return false; } catch { /* it went away just now */ }
        rmSync(this.lock, { force: true });
      }
    }
    return false;
  }

  private load() {
    let text: string;
    try { text = readFileSync(this.file, 'utf8'); } catch (error) { if ((error as NodeJS.ErrnoException).code === 'ENOENT') return; throw error; }
    const lines = text.split('\n'), last = lines.pop()!; // empty, or cut off by a crash
    // A damaged end of a line joins it with the next one, so look for whole changes inside.
    const found = lines.flatMap(l => whole(l) ? [l] : l.split(/(?=[0-9a-f]{8} \{"do":")/)), good = [...found, last].filter(whole);
    for (const part of good) super.change(parse(part.slice(9)) as Change);
    const damaged = found.filter(part => !whole(part)).length;
    if (damaged) super.change({ do: 'lost', lost: { full: 0, refused: 0, invalid: damaged } });
  }

  /** Writes only what still counts, beside the old file, and then takes its place in one step. */
  private compact() {
    const now: Change[] = [
      ...[...this.values].map(([key, value]): Change => ({ do: 'set', key, value })), { do: 'lost', lost: this.lost },
      ...[...this.list.values()].map((item): Change => ({ do: 'put', item })), ...[...this.rows.values()].map((row: Row): Change => ({ do: 'add', row })),
    ];
    const text = now.map(line).join(''), fresh = `${this.file}.new`;
    writeNow(fresh, text);
    renameSync(fresh, this.file);
    this.written = text.length;
    this.compactAt = text.length * 2 + GARBAGE;
  }

  protected override change(change: Change) {
    super.change(change);
    if (!this.saved) return;
    try {
      const text = line(change);
      appendFileSync(this.file, text, { mode: 0o600 });
      if ((this.written += text.length) > this.compactAt) this.compact();
    } catch { this.saved = false; } // the app goes on in memory until the next start
  }

  override get(key: string) {
    const value = super.get(key);
    if (key !== 'consent' || value === '0') return value;
    const no = existsSync(this.refused), before = this.saved && existsSync(this.before);
    if (!no && !before) return value;
    if (no) this.change({ do: 'set', key: 'consent', value: '0' });
    this.change({ do: 'set', key: 'session', value: null });
    void this.forget();
    if (before) try { rmSync(this.before, { force: true }); } catch { /* then it is deleted once more */ }
    return no ? '0' : value;
  }
  /** A refusal is on the disk when this returns. */
  override set(key: string, value: string | null) {
    if (key === 'consent') try {
      if (value === '0') writeNow(this.refused, '');
      else if (this.saved) { this.get(key); rmSync(this.refused, { force: true }); rmSync(this.before, { force: true }); }
      else if (existsSync(this.refused)) renameSync(this.refused, this.before);
    } catch { /* then it counts for this process */ }
    super.set(key, value);
  }

  override close() {
    clearInterval(this.beat);
    if (this.saved) try { this.compact(); rmSync(this.lock, { force: true }); } catch { /* the file is whole in any case */ }
    this.saved = false;
  }
}

function alive(pid: number) { try { process.kill(pid, 0); return true; } catch (error) { return (error as NodeJS.ErrnoException).code === 'EPERM'; } }

const SYSTEMS: Partial<Record<NodeJS.Platform, string>> = { win32: 'windows', darwin: 'macos', linux: 'linux' };

/** Electron knows the version that people see. Without it, macOS only gives the one of its kernel. */
function about(language?: string) {
  const { getSystemVersion } = process as { getSystemVersion?: () => string }, system = SYSTEMS[platform()];
  const version = getSystemVersion?.() ?? (system === 'macos' ? '' : release());
  return { language: language ?? Intl.DateTimeFormat().resolvedOptions().locale, system, system_version: /^\d+(\.\d+)*/.exec(version)?.[0] };
}

export interface NodeOptions extends Options {
  /** A folder of the app for this library alone, for example `join(app.getPath('userData'), 'dwell')`. */
  folder: string;
  /** Starts as the language of the system. In Electron `app.getLocale()` is better. */
  language?: string;
}

export interface NodeDwell extends Dwell {
  /** Answers a page that uses `dwell-sdk/bridge`. Something wrong gives `{ error }` and never throws. */
  call(method: unknown, args?: unknown): Promise<unknown>;
}

const wrong = (what: string) => ({ error: what });

class NodeCore extends Core implements NodeDwell {
  async call(method: unknown, args: unknown = []): Promise<unknown> {
    if (!Array.isArray(args)) return wrong('The arguments must be a list.');
    const [a, b, c] = args as unknown[], done = (_: void) => null, group = (value: unknown) => value == null || isGroup(value);
    switch (method) {
      case 'setConsent': return typeof a === 'boolean' ? done(this.setConsent(a)) : wrong('setConsent needs true or false.');
      case 'track': return typeof a === 'string' && group(b) ? done(this.track(a, (b ?? undefined) as Props | undefined)) : wrong('track needs a name and may have properties.');
      case 'identify': return typeof a === 'string' ? done(this.identify(a)) : wrong('identify needs a token.');
      case 'reset': return done(this.reset());
      case 'login': {
        const { says, token } = isGroup(a) ? a : {};
        if (says === 'token' ? typeof token !== 'string' : says !== 'nobody' && says !== 'unknown') return wrong('login needs what the login says.');
        return done(await this.loginSays(says === 'token' ? token as string : says === 'nobody' ? null : undefined));
      }
      case 'feedback': return this.feedback(a as Kind, (b ?? null) as number | null, (c ?? '') as string);
      case 'setDetails': return isGroup(a) ? done(this.setDetails(a as Details)) : wrong('setDetails needs an object.');
      case 'setInUse': return typeof a === 'boolean' ? done(this.setInUse(a)) : wrong('setInUse needs true or false.');
      case 'status': return this.status();
      case 'flush': return done(await this.flush());
      case 'config.snapshot': return { ...this.config.snapshot(), needsToken: await this.needsToken() }; // the page looks here once a minute anyway
      case 'config.refresh': return this.config.refresh();
      case 'config.apply': return this.config.apply();
      default: return wrong(`Unknown method ${String(method).slice(0, 100)}.`);
    }
  }
}

/** A plain connection. `fetch` of Node can be told to send everything through a proxy, and that would carry `http` out of the computer. */
function direct(url: string, { method, headers, body, signal }: RequestInit): Promise<Response> {
  return new Promise((good, bad) => {
    const ask = request(url, { method, headers: headers as Record<string, string>, signal: signal!, agent: new Agent() }, answer => {
      const status = answer.statusCode!, empty = status === 204 || status === 304;
      if (empty) answer.resume();
      try { good(new Response(empty ? null : Readable.toWeb(answer) as ReadableStream, { status, headers: Object.entries(answer.headers).map(([k, v]) => [k, String(v)]) })); } catch (error) { bad(error); }
    });
    ask.on('error', bad).end(body);
  });
}

/** `inside` replaces parts of the platform, for tests. */
export function createDwell(given: NodeOptions, inside: Partial<Platform> = {}): NodeDwell {
  const options = { ...given };
  return new NodeCore(options, {
    name: 'desktop', store: inside.store ?? new FileStore(options.folder), fetch: (url, init = {}) => String(url).startsWith('http:') ? direct(String(url), init) : fetch(url, init), random: Math.random, alone: run => run(), about: () => about(options.language),
    // performance.now() stands still while the computer sleeps, the time since its start does not.
    clock: { ...clock, forward: () => uptime() * 1000 }, pages: false, idle: Infinity, sleep: 0, ...inside,
  });
}
