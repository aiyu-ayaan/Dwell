// The browser side: small values in localStorage, the queue in IndexedDB, both shared by all tabs.
import { type Platform, clock } from './platform.ts';
import { type Item, type Lost, type Row, type Store, MemoryStore, counts, nothingLost, sum, upTo } from './store.ts';

const NAME = 'dwell', MAX = 5_000_000, MIRROR = 60_000;
interface Meta { bytes: number; events: number; lost: Lost }

const result = <T>(r: IDBRequest<T>) => new Promise<T>((good, bad) => { r.onsuccess = () => good(r.result); r.onerror = () => bad(r.error); });

// shortcut: one website has one queue, also with two different Dwell apps on it; give the names a prefix when somebody needs that.
export class WebStore implements Store {
  private db: Promise<IDBDatabase>;
  private memory: MemoryStore;
  private broken = false;
  private blocked = false;
  private max: number;
  /** The newest events of this page, for its last request. */
  private mine = new Map<string, Row>();
  private mineSize = 0;
  /** Links and feedback of this page, in case the storage fails before they are sent. */
  private own = new Map<string, Item>();

  constructor(max = MAX) {
    this.max = max;
    this.memory = new MemoryStore(max);
    this.db = new Promise((good, bad) => {
      const open = indexedDB.open(NAME, 1); // throws in some browsers when storage is blocked
      open.onupgradeneeded = () => {
        open.result.createObjectStore('events', { autoIncrement: true }).createIndex('id', 'id', { unique: true });
        open.result.createObjectStore('items', { keyPath: 'id' });
        open.result.createObjectStore('meta');
      };
      open.onsuccess = () => { open.result.onversionchange = () => open.result.close(); good(open.result); };
      open.onerror = () => bad(open.error);
    });
    this.db.catch(() => this.fail());
  }

  get saved() { return !this.broken && !this.blocked; }
  private fail() {
    if (this.broken) return;
    this.broken = true;
    for (const row of this.mine.values()) void this.memory.add(row);
    for (const item of this.own.values()) void this.memory.put(item);
  }

  /** One transaction that happens whole or not at all. When the storage fails, the page goes on in memory. */
  private async use<T>(mode: IDBTransactionMode, work: (t: IDBTransaction) => Promise<T>, instead: (m: MemoryStore) => Promise<T>): Promise<T> {
    if (!this.broken) try {
      const t = (await this.db).transaction(['events', 'items', 'meta'], mode), end = new Promise<void>((good, bad) => { t.oncomplete = () => good(); t.onabort = t.onerror = () => bad(t.error); });
      const [value] = await Promise.all([work(t), end]);
      return value;
    } catch { this.fail(); }
    return instead(this.memory);
  }
  private async meta(t: IDBTransaction): Promise<Meta> { return await result<Meta | undefined>(t.objectStore('meta').get('')) ?? { bytes: 0, events: 0, lost: nothingLost() }; }

  get(key: string) { try { return this.memory.get(key) ?? localStorage.getItem(`${NAME}.${key}`); } catch { return this.memory.get(key); } }
  set(key: string, value: string | null) {
    try {
      if (value === null) localStorage.removeItem(`${NAME}.${key}`); else localStorage.setItem(`${NAME}.${key}`, value);
      this.memory.set(key, null);
    } catch { this.blocked = true; this.memory.set(key, value); }
  }

  async add(row: Row, reported?: Lost) {
    if (this.broken) return this.memory.add(row, reported);
    this.mine.set(row.id, row); this.mineSize += row.size;
    for (const old of this.mine.values()) { if (this.mineSize <= MIRROR) break; this.unmirror(old.id); }
    return this.use('readwrite', async t => {
      const events = t.objectStore('events'), meta = await this.meta(t);
      events.add(row);
      meta.bytes += row.size; meta.events++;
      if (reported) meta.lost = sum(meta.lost, reported, -1);
      for (let cursor = meta.bytes > this.max ? await result(events.openCursor()) : null; cursor && meta.bytes > this.max; cursor = await result(events.openCursor())) {
        const old = cursor.value as Row;
        cursor.delete();
        meta.bytes -= old.size; meta.events--; meta.lost.full += counts(old);
      }
      t.objectStore('meta').put(meta, '');
      return meta.events;
    }, async m => (await m.waiting()).events); // fail() has already given it all events of this page
  }
  first(count: number, size: number) { return this.use('readonly', async t => upTo(await result<Row[]>(t.objectStore('events').getAll(null, count)), count, size), m => m.first(count, size)); }
  recent(size: number) { return this.broken ? this.memory.recent(size) : upTo(this.mine.values(), Infinity, size); }
  private unmirror(id: string) { this.mineSize -= this.mine.get(id)?.size ?? 0; this.mine.delete(id); }

  remove(ids: string[], refused: number) {
    for (const id of ids) this.unmirror(id);
    return this.use('readwrite', async t => {
      const events = t.objectStore('events'), byId = events.index('id'), meta = await this.meta(t);
      meta.lost.refused += refused;
      for (const id of ids) {
        const [key, row] = await Promise.all([result(byId.getKey(id)), result<Row | undefined>(byId.get(id))]);
        if (key === undefined || !row) continue; // another tab was faster
        events.delete(key);
        meta.bytes -= row.size; meta.events--;
      }
      t.objectStore('meta').put(meta, '');
    }, m => m.remove(ids, refused));
  }
  lose(invalid: number) {
    return this.use('readwrite', async t => { const meta = await this.meta(t); meta.lost.invalid += invalid; t.objectStore('meta').put(meta, ''); }, m => m.lose(invalid));
  }
  waiting() { return this.use('readonly', async t => { const { events, lost } = await this.meta(t); return { events, lost }; }, m => m.waiting()); }
  items() { return this.use('readonly', t => result<Item[]>(t.objectStore('items').getAll()), m => m.items()); }
  put(item: Item) { this.own.set(item.id, item); return this.use('readwrite', async t => { t.objectStore('items').put(item); }, m => m.put(item)); }
  take(id: string) { this.own.delete(id); return this.use('readwrite', async t => { t.objectStore('items').delete(id); }, m => m.take(id)); }
  forget() {
    this.mine.clear(); this.mineSize = 0;
    for (const item of this.own.values()) if ('link' in item) this.own.delete(item.id);
    return this.use('readwrite', async t => {
      const items = t.objectStore('items');
      t.objectStore('events').clear(); t.objectStore('meta').clear();
      for (const item of await result<Item[]>(items.getAll())) if ('link' in item) items.delete(item.id);
    }, m => m.forget());
  }
  close() { void this.db.then(db => db.close(), () => {}); }
}

/** Browsers no longer tell the exact version of the system, so it is not sent. */
function system(): string | undefined {
  const agent = navigator.userAgent;
  if (/iPhone|iPad|iPod/.test(agent) || /Macintosh/.test(agent) && navigator.maxTouchPoints > 1) return 'ios';
  return ([[/Android/, 'android'], [/CrOS/, 'chromeos'], [/Windows/, 'windows'], [/Macintosh/, 'macos'], [/Linux/, 'linux']] as const).find(([sign]) => sign.test(agent))?.[1];
}

/** For example "Firefox 140". Never the whole user agent. Edge and Opera also name Chrome, and Chrome also names Safari, so the order counts. */
export function device(agent = navigator.userAgent): string | undefined {
  for (const [name, sign] of [['Edge', /Edg(?:e|A|iOS)?\/(\d+)/], ['Opera', /OPR\/(\d+)/], ['Samsung Internet', /SamsungBrowser\/(\d+)/], ['Firefox', /(?:Firefox|FxiOS)\/(\d+)/], ['Chrome', /(?:Chrome|CriOS)\/(\d+)/], ['Safari', /Version\/(\d+).*Safari/]] as const) {
    const version = sign.exec(agent)?.[1];
    if (version) return `${name} ${version}`;
  }
  return undefined;
}

/** One tab at a time. Without locks each tab may send, and repeats count once. Chrome has them and refuses when site data is blocked. */
async function alone(run: () => Promise<void>, what = 'send') {
  let began = false;
  const once = () => { began = true; return run(); };
  try { await navigator.locks.request(`dwell-${what}`, once); } catch (error) { if (began) throw error; await run(); }
}

export const browser = (): Platform => ({
  name: 'web', store: new WebStore(), clock, fetch: (...args) => fetch(...args), random: Math.random, about: () => ({ language: navigator.language, system: system() }), device,
  alone, pages: true, idle: 5 * 60_000, sleep: 7 * 86_400_000,
});

/** For server-side rendering: valid calls that do nothing. */
export const nowhere = (): Platform => ({
  name: 'web', store: new MemoryStore(0), clock, fetch: () => Promise.reject(new Error('off')), random: Math.random, about: () => ({}), alone: async () => {}, pages: true, idle: 0, sleep: 0, off: true,
});
