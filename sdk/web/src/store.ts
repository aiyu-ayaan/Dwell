// What is kept on the device. The same operations work in memory, in a file and in IndexedDB.
import { type Kind } from './rules.ts';

/** `text` is the event as it is sent. `forward` and `run` stay on the device and find its age when the clock changed. */
export interface Row { id: string; name: string; ts: number; forward: number; run: string; text: string; size: number }
export interface Lost { full: number; refused: number; invalid: number }
/** What is sent before events and never removed to make room. A link has the ID of its visitor. `tried`: a fresh token was asked for once. `stale`: it still waits for that. */
export type Item = { id: string; link: { sub: string; token: string; again: boolean; tried?: boolean; stale?: boolean } } | { id: string; feedback: { version: string; kind: Kind; score: number | null; message: string; /** Of the device it was written on. */ system?: string; system_version?: string; device?: string; language?: string } };

export interface Store {
  /** False when everything is lost at the end of the page or process. */
  readonly saved: boolean;
  /** Small values, there at once and shared by all tabs. */
  get(key: string): string | null;
  set(key: string, value: string | null): void;
  /** Makes room by removing the oldest and counts those as `full`. Gives the number of waiting events. `reported` is taken off the counts. */
  add(row: Row, reported?: Lost): Promise<number>;
  /** The oldest events, up to this many and this many bytes. */
  first(count: number, size: number): Promise<Row[]>;
  /** Events of this page or process, without waiting. For the moment when a page goes away. */
  recent(size: number): Row[];
  remove(ids: string[], refused: number): Promise<void>;
  lose(invalid: number): Promise<void>;
  waiting(): Promise<{ events: number; lost: Lost }>;
  items(): Promise<Item[]>;
  put(item: Item): Promise<void>;
  take(id: string): Promise<void>;
  /** Consent was withdrawn: no events and links any more. Feedback stays, it was sent on purpose. */
  forget(): Promise<void>;
  close(): void;
}

export const nothingLost = (): Lost => ({ full: 0, refused: 0, invalid: 0 });
export const sum = (a: Lost, b: Lost, sign = 1): Lost => ({ full: a.full + sign * b.full, refused: a.refused + sign * b.refused, invalid: a.invalid + sign * b.invalid });
/** A lost report about lost events is not one of the app's events. */
export const counts = (row: Row) => row.name === 'events_dropped' ? 0 : 1;

export function upTo(rows: Iterable<Row>, count: number, size: number): Row[] {
  const some: Row[] = [];
  for (const row of rows) {
    if (some.length === count || (size -= row.size + 1) < 0) break;
    some.push(row);
  }
  return some;
}

export type Change =
  | { do: 'set'; key: string; value: string | null } | { do: 'add'; row: Row; reported?: Lost } | { do: 'remove'; ids: string[]; refused: number }
  | { do: 'lost'; lost: Lost } | { do: 'put'; item: Item } | { do: 'take'; id: string } | { do: 'forget' };

/** Every change goes through `change`, so a file only has to write the changes down and do them again at the next start. */
export class MemoryStore implements Store {
  saved = false;
  protected values = new Map<string, string>();
  protected rows = new Map<string, Row>();
  protected list = new Map<string, Item>();
  protected lost = nothingLost();
  private size = 0;
  private max: number;
  constructor(max: number) { this.max = max; }

  protected change(c: Change): void {
    if (c.do === 'set') { if (c.value === null) this.values.delete(c.key); else this.values.set(c.key, c.value); }
    else if (c.do === 'add') {
      if (c.reported) this.lost = sum(this.lost, c.reported, -1);
      this.rows.set(c.row.id, c.row);
      this.size += c.row.size;
      for (const old of this.rows.values()) { if (this.size <= this.max) break; this.lost.full += counts(old); this.drop(old.id); }
    }
    else if (c.do === 'remove') { c.ids.forEach(id => this.drop(id)); this.lost.refused += c.refused; }
    else if (c.do === 'lost') this.lost = sum(this.lost, c.lost);
    else if (c.do === 'put') this.list.set(c.item.id, c.item);
    else if (c.do === 'take') this.list.delete(c.id);
    else {
      this.rows.clear(); this.size = 0; this.lost = nothingLost();
      for (const item of this.list.values()) if ('link' in item) this.list.delete(item.id);
    }
  }
  private drop(id: string) { this.size -= this.rows.get(id)?.size ?? 0; this.rows.delete(id); }

  get(key: string) { return this.values.get(key) ?? null; }
  set(key: string, value: string | null) { if (this.get(key) !== value) this.change({ do: 'set', key, value }); }
  async add(row: Row, reported?: Lost) { this.change({ do: 'add', row, reported }); return this.rows.size; }
  async first(count: number, size: number) { return upTo(this.rows.values(), count, size); }
  recent(size: number) { return upTo(this.rows.values(), Infinity, size); }
  async remove(ids: string[], refused: number) { this.change({ do: 'remove', ids, refused }); }
  async lose(invalid: number) { this.change({ do: 'lost', lost: { full: 0, refused: 0, invalid } }); }
  async waiting() { return { events: this.rows.size, lost: { ...this.lost } }; }
  async items() { return [...this.list.values()]; }
  async put(item: Item) { this.change({ do: 'put', item }); }
  async take(id: string) { this.change({ do: 'take', id }); }
  async forget() { this.change({ do: 'forget' }); }
  close() {}
}
