import type { LoginKind } from './login.ts';

export type Role = 'viewer' | 'editor' | 'owner';
export type Platform = 'web' | 'desktop' | 'android';
export type Provider = { id: number; kind: string; name: string };
export type Detail = 'off' | 'country' | 'region' | 'city';
/** `people` is null while ClickHouse is down. `connected` are the platforms that sent something. `tone` is set by Shell: 1 to 3, the colour. */
export type App = { id: number; name: string; /** For emulators and local builds. Never counted with the others. */ dev: boolean; time_zone: string; platforms: Platform[]; role: Role; open_feedback: number; icon: string | null; location_detail: Detail; shares_accounts: boolean; /** It can say who signed in, in one of the two ways that follow. */ signs_in: boolean; sign_in_key: boolean; login: LoginKind | null; /** What the team calls what people do, by the name for developers. */ event_names: Record<string, string>; people: number | null; connected: Platform[]; tone: number };
/** `role` counts for all apps, also later ones. `apps` holds roles for single apps. */
export type Access = { role: Role | null; apps: Record<string, Role> };
export type Member = Access & { id: number; name: string; email: string; must_change_password: boolean };
export type TeamMember = Member & { second_factor: boolean };
export type Build = { package: string; sha256: string; allowed: boolean; last_seen: string | null };
export type Agent = { id: number; name: string; can_change: boolean; created_at: string; last_used: string | null };
/** Where the team hears about new feedback. Its address and passwords never come back. */
export type Channel = { id: string; kind: 'discord' | 'ntfy' | 'email'; name: string; paused: boolean; error: string; sent_at: string | null; waiting: number };
export type Me = { member: Member; has_password: boolean; providers: number[]; second_factor: boolean; /** How many are left. */ recovery_codes: number };
/** `path` draws the dark dots, one unit each, on a square of `size`. */
export type FactorSetup = { secret: string; link: string; qr: { size: number; path: string } };
/** What an app remembers and what devices said. `anonymous`: nothing outlasts a visit. */
export type Privacy = { anonymous: boolean; server_key: boolean; consent: { purpose: string; agreed: number; refused: number }[] };
export type System = 'windows' | 'macos' | 'linux' | 'android' | 'ios' | 'chromeos';
/** Something the app says when it asks, for example plan is "pro". One of the values is enough. */
export type AppDetail = { name: string; how: 'is' | 'contains' | 'from' | 'below'; values: string[] };
/** `built_in`: no value is sent, and the app uses its own. Times are UTC. */
export type Rule = { platforms: Platform[]; from: string | null; below: string | null; countries: string[]; languages: string[]; systems: System[]; system_from: string | null; system_below: string | null; starts: string | null; ends: string | null; details: AppDetail[]; percent: number; value: unknown; built_in: boolean };
/** Controls with the same `share_group` give their shares to the same people. */
export type Setting = { name: string; about: string; unit: string; value: unknown; rules: Rule[]; off: boolean; share_group: string; built_in: boolean };
export type Kind = 'switch' | 'number' | 'text' | 'json';
export type Control = Setting & { app: number; key: string; kind: Kind; version: number };
export type Feedback = { app: number; id: string; kind: 'problem' | 'idea' | 'rating' | 'other'; score: number | null; message: string; platform: Platform; version: string; country: string; at: string; system: string; system_version: string; device: string; language: string };

/** One line for each app, platform and score. Only the newest rating of each device counts. `recent`: from the last 30 days. */
export type Rating = { app: number; platform: Platform; score: number; count: number; recent: number };

export type Metric = 'people' | 'fresh' | 'visits' | 'time';
/** `back`: percent of new people who returned after 1, 7 and 30 days. null: too early to know. Times are seconds. */
export type Sum = Record<Metric, number> & { most_time: number; average_time: number; /** So many of the people are recognised on all their devices. */ signed_in: number; back: (number | null)[]; /** The same, but only on the platform they started on. */ back_same: (number | null)[]; before: Record<Metric, number> };
/** App 0 and platform '' mean all of them. */
export type Part = { app: number; platform: Platform | ''; sum: Sum; days: Record<Metric, number[]> };
export type Overview = { days: string[]; now: number; recent: { app: number; name: string; platform: Platform; at: number }[]; all: Part; apps: Part[]; platforms: Part[] };
export type Usage = {
  first: string; last: string; people: number; app_people: { app: number; people: number }[]; normal_day: number;
  actions: { app: number; name: string; platforms: Platform[]; people: number; times: number; people_before: number; days: number[] }[]; versions: { app: number; platform: Platform; version: string; people: number }[];
  weeks: { week: string; people: number; back: (number | null)[] }[]; life: { fresh: number; known: number; back: number; quiet: number };
  /** Events that devices had to throw away. */ lost: number;
};
/** A path lists what somebody used, in the order of the first time. */
export type Path = { path: string[]; people: number };
export type Devices = { people: { app: number; platform: Platform | ''; people: number }[]; platforms: Path[]; apps: Path[]; actions: { app: number; platform: Platform; name: string; people: number }[] };
/** `small_places`: the countries with few people, only when asked with small=true. */
export type Places = { small_places?: string[]; small: number; unknown: number; places: { place: string; people: number }[] };
/** Platform '' means all of them. */
export type EventPart = { platform: Platform | ''; people: number; times: number; before: { people: number; times: number }; days: { people: number[]; times: number[] } };
export type EventNumbers = { days: string[]; everyone: number; all: EventPart; platforms: EventPart[]; /** The three most common values, when split by a custom field. */ values: { value: unknown; people: number; times: number; days: EventPart['days'] }[] };
/** `kind` is null while nothing has arrived. `name` is empty until somebody describes the field. */
export type Field = { key: string; described: boolean; name: string; about: string; unit: string; kind: 'text' | 'number' | 'switch' | 'json' | 'mixed' | null; events: string[]; people: number };
/** The one list of names for all platforms. `missing`: it arrived in the last 7 days and is not on the list. `last` is null while nothing has arrived. */
export type EventName = { name: string; listed: boolean; title: string; about: string; platforms: Platform[]; last: string | null; missing: boolean };
/** `differ`: fields that come in several types with the same event. Without `started` there is nothing to compare with. */
export type EventNames = { started: boolean; events: EventName[]; differ: { event: string; key: string; sent: { platform: Platform; kinds: NonNullable<Field['kind']>[] }[] }[] };
/** `numbers` is null when a value is not a number. */
export type FieldNumbers = { people: number; times: number; different: number; numbers: Record<'low' | 'typical' | 'average' | 'high' | 'total', number> | null; values: { value: unknown; people: number; times: number }[] };
export type Known = { app: number; visitor: string; /** The company's own ID, when somebody signed in. */ user: string | null; platforms: Platform[]; version: string; country: string; days: number; visits: number; last: number };
export type Person = {
  user: string | null; /** All days together. Two devices at the same time count once. */ minutes: number;
  first: number; last: number; from: string; to: string; days: { day: string; platform: Platform; minutes: number }[];
  events: { id: string; name: string; at: number; day: string; platform: Platform; version: string; props: string }[];
  devices: { install: string; platform: Platform; version: string; country: string; region: string; city: string; first: number; last: number }[];
  fields: { key: string; name: string; unit: string }[]; controls: { key: string; name: string; value: unknown; built_in: boolean }[]; feedback: { id: string; kind: string; score: number | null; message: string; platform: Platform; version: string; at: string; system: string; system_version: string; device: string; language: string }[]; consent: { install: string; platform: Platform; purpose: string; agreed: boolean; at: string }[];
};

/** Its message is written for the person and can be shown as it is. */
export class Failed extends Error {
  status: number;
  constructor(status: number, message: string) { super(message); this.status = status; }
}

export type ApiOptions = {
  signal?: AbortSignal;
  /** Cache TTL in milliseconds for GET requests. Pass 0 to bypass reading cached values. */
  ttl?: number;
};

/** Default GET cache lifetimes for metadata read on every route change. */
const DEFAULT_TTL: Record<string, number> = {
  '/me': 30_000,
  '/apps': 30_000,
};
const MAX_CACHE = 64;

type CacheEntry = { value: unknown; expires: number };
type InFlightEntry = { promise: Promise<unknown>; controller: AbortController; waiters: number; stale: boolean };

const cache = new Map<string, CacheEntry>();
const inFlight = new Map<string, InFlightEntry>();

function defaultTtl(path: string): number {
  return DEFAULT_TTL[path] ?? 0;
}

function storeCache(path: string, value: unknown, ttl: number) {
  if (ttl <= 0) return;
  if (cache.has(path)) cache.delete(path);
  else if (cache.size >= MAX_CACHE) {
    const oldest = cache.keys().next().value;
    if (oldest !== undefined) cache.delete(oldest);
  }
  cache.set(path, { value, expires: Date.now() + ttl });
}

/** Clears cached GET responses (all, or those matching `prefix`) and prevents stale in-flight GETs from repopulating them. */
export function invalidate(prefix?: string) {
  if (!prefix) {
    cache.clear();
    for (const entry of inFlight.values()) entry.stale = true;
    return;
  }
  for (const key of cache.keys()) if (key.startsWith(prefix)) cache.delete(key);
  for (const [key, entry] of inFlight) if (key.startsWith(prefix)) entry.stale = true;
}

function isAbortError(e: unknown): boolean {
  return e instanceof DOMException && e.name === 'AbortError' || (e instanceof Error && e.name === 'AbortError');
}

function abortReason(signal: AbortSignal): unknown {
  return signal.reason ?? new DOMException('The operation was aborted.', 'AbortError');
}

async function performFetch<T>(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      signal,
      ...(body === undefined ? {} : { headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }),
    });
  } catch (e) {
    if (signal?.aborted || isAbortError(e)) throw signal?.aborted ? abortReason(signal) : e;
    throw new Failed(0, 'Dwell cannot be reached. Check your connection and try again.');
  }
  const text = await response.text();
  if (response.ok) return (text ? JSON.parse(text) : undefined) as T;
  throw new Failed(response.status, reason(response.status, text));
}

/** Sends a request to the admin service. Answers without content give undefined. */
export async function api<T = void>(method: string, path: string, body?: unknown, options?: ApiOptions): Promise<T> {
  const signal = options?.signal;
  if (signal?.aborted) throw abortReason(signal);

  const upper = method.toUpperCase();
  if (upper !== 'GET') {
    const result = await performFetch<T>(upper, path, body, signal);
    if (upper !== 'HEAD') invalidate();
    return result;
  }

  const ttl = options?.ttl ?? defaultTtl(path);
  if (ttl > 0) {
    const hit = cache.get(path);
    if (hit && hit.expires > Date.now()) return hit.value as T;
    if (hit) cache.delete(path);
  }

  let entry = inFlight.get(path);
  if (!entry) {
    const controller = new AbortController();
    const created: InFlightEntry = {
      controller,
      waiters: 0,
      stale: false,
      promise: performFetch<T>('GET', path, undefined, controller.signal).then(value => {
        if (!created.stale) storeCache(path, value, ttl);
        return value;
      }).finally(() => {
        if (inFlight.get(path) === created) inFlight.delete(path);
      }),
    };
    inFlight.set(path, created);
    entry = created;
  }

  entry.waiters++;
  if (!signal) {
    try {
      return (await entry.promise) as T;
    } finally {
      entry.waiters = Math.max(0, entry.waiters - 1);
    }
  }

  const shared = entry;
  return await new Promise<T>((resolve, reject) => {
    let settled = false;
    const onAbort = () => {
      if (settled) return;
      settled = true;
      shared.waiters = Math.max(0, shared.waiters - 1);
      if (shared.waiters === 0) {
        if (inFlight.get(path) === shared) inFlight.delete(path);
        shared.controller.abort();
      }
      reject(abortReason(signal));
    };
    signal.addEventListener('abort', onAbort, { once: true });
    shared.promise.then(
      value => {
        if (settled) return;
        settled = true;
        signal.removeEventListener('abort', onAbort);
        shared.waiters = Math.max(0, shared.waiters - 1);
        resolve(value as T);
      },
      err => {
        if (settled) return;
        settled = true;
        signal.removeEventListener('abort', onAbort);
        shared.waiters = Math.max(0, shared.waiters - 1);
        reject(err);
      },
    );
  });
}

/** nginx answers with its own page instead of JSON when it is too busy or a service is down. */
export function reason(status: number, text: string): string {
  try {
    const { error } = JSON.parse(text) as { error?: unknown };
    if (typeof error === 'string') return `${error}.`;
  } catch { /* not from the admin service */ }
  if (status === 429) return 'Too many attempts. Wait a minute and try again.';
  if (status >= 500) return 'Dwell is not ready. Try again in a moment.';
  return 'That did not work. Reload the page and try again.';
}

export const message = (e: unknown) => e instanceof Error ? e.message : String(e);

/** What the way back from a login service reports in the address. */
export function returnError(search: string): string {
  const code = new URLSearchParams(search).get('error');
  if (!code) return '';
  return ({
    'not-connected': 'This account is not connected to anyone in the team. Open your invite link, or sign in with your password.',
    'already-connected': 'This account already belongs to someone else in the team.',
    'second-factor': 'You use two-step sign-in, so this link needs a password. Open it again and choose one. You can connect the login service afterwards in your account.',
    'try-again': 'The sign-in took too long. Try again.',
  } as Record<string, string>)[code] ?? 'The login service did not confirm who you are. Try again.';
}
