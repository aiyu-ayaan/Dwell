// Runs in a real browser, because Node has no IndexedDB and no Web Locks. Each result goes back to the test.
import { createDwell } from '../../src/index.ts';
import { type Row } from '../../src/store.ts';
import { WebStore } from '../../src/web.ts';

const results: Record<string, unknown> = {};
const row = (id: string, name = id): Row => ({ id, name, ts: 1, forward: 1, run: 'r', text: `"${id}"`, size: 100 });
const ids = async (s: WebStore, size = 1e6) => (await s.first(500, size)).map(r => r.id);

async function store() {
  const s = new WebStore(1000);
  const counts = await Promise.all(Array.from({ length: 12 }, (_, i) => s.add(row(`e${i}`, i === 0 ? 'events_dropped' : `e${i}`))));
  results.counts = counts;
  results.full = [await ids(s), await s.waiting()];
  results.few = [(await s.first(2, 1e6)).length, (await ids(s, 350)).length, s.recent(350).length];
  await s.add(row('report', 'events_dropped'), { full: 1, refused: 0, invalid: 0 });
  await s.remove(['e5', 'e6', 'unknown', 'e5'], 2); await s.lose(3);
  results.removed = [await ids(s), await s.waiting()];
  await s.put({ id: 'v', link: { sub: '1', token: 't', again: false } }); await s.put({ id: 'f', feedback: { version: '1', kind: 'idea', score: null, message: 'x' } });
  results.other = [await ids(new WebStore(1000)), (await new WebStore(1000).items()).length];
  await s.forget();
  results.forgot = [await s.waiting(), (await s.items()).map(i => i.id), s.recent(1e6).length];
  await s.take('f');
  s.close();
  // The database is closed under it: the page goes on in memory with the events it has.
  const broken = new WebStore(1000);
  await broken.add(row('kept')); await broken.put({ id: 'early', feedback: { version: '1', kind: 'idea', score: null, message: 'x' } }); broken.close(); await new Promise(done => setTimeout(done));
  await broken.add(row('later')); await broken.put({ id: 'f', feedback: { version: '1', kind: 'idea', score: null, message: 'x' } });
  results.broken = [broken.saved, await ids(broken), (await broken.items()).map(i => i.id)];
  const last = new WebStore(1000); await last.forget(); await last.take('early');
}

async function tabs() {
  localStorage.setItem('dwell.consent', '1');
  let left = 4;
  const all = new Promise<void>(done => addEventListener('message', () => { if (!--left) done(); }));
  for (let i = 0; i < 4; i++) { const f = document.createElement('iframe'); f.src = 'tab.html?events=30'; document.body.append(f); }
  await all;
  const s = new WebStore();
  results.left = await s.waiting();
}

async function blocked() {
  Object.defineProperty(window, 'indexedDB', { value: undefined }); Object.defineProperty(window, 'localStorage', { get() { throw new DOMException('blocked', 'SecurityError'); } });
  const dwell = createDwell({ url: location.origin, appKey: 'app_blocked', version: '1' });
  dwell.setConsent(true); dwell.track('from_memory');
  await dwell.flush();
  results.blocked = await dwell.status();
}

try { await store(); await tabs(); await blocked(); } catch (error) { results.error = String((error as Error).stack); }
await fetch('/result', { method: 'POST', body: JSON.stringify(results) });
