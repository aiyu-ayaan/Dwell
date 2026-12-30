import { device } from '../src/web.ts';
// The website's client in Node, with a stand-in for the window. What needs a real browser is in browser.test.ts.
import assert from 'node:assert/strict';
import { afterEach } from 'node:test';
import { createDwell } from '../src/index.ts';
import { MemoryStore } from '../src/store.ts';
import { FakeClock, FakeServer, HOUR, MINUTE, SECOND, START, settle, test, token } from './fake.ts';

/** Pages of one website: the same storage and clock, each with a window of its own. */
function site() {
  const clock = new FakeClock(), server = new FakeServer(clock), store = Object.assign(new MemoryStore(5_000_000), { saved: true });
  const page = (visible = true) => {
    const window = new EventTarget(), document = Object.assign(new EventTarget(), { visibilityState: visible ? 'visible' : 'hidden' });
    Object.assign(globalThis, { window, document }); // the client takes them at its start
    const dwell = createDwell({ url: 'https://dwell.example', appKey: 'app_web', version: '1.0.0' }, { clock, store, fetch: server.fetch, random: () => 0, alone: run => run(), about: () => ({ language: 'de', system: 'linux' }) });
    const see = (state: 'visible' | 'hidden') => { Object.assign(globalThis, { document, window }); document.visibilityState = state; document.dispatchEvent(new Event('visibilitychange')); };
    return { dwell, window, show: () => see('visible'), hide: () => see('hidden'), happen: (name: string, more = {}) => window.dispatchEvent(Object.assign(new Event(name), more)) };
  };
  const seen = () => [...server.events.values()].sort((a, b) => a.ts - b.ts).map(e => [e.name, e.ts - START]);
  return { clock, server, store, page, seen };
}
afterEach(() => { for (const name of ['window', 'document']) Reflect.deleteProperty(globalThis, name); });

test('a known day of use on a website', async () => {
  const { clock, server, page, seen } = site();
  const first = page(); first.dwell.setConsent(true); await settle();
  first.dwell.track('page_seen', { page: 'home' });
  for (let i = 0; i < 9; i++) { await clock.go(MINUTE); first.happen('pointermove'); }
  // to another page of the site
  first.hide(); first.happen('pagehide');
  await clock.go(SECOND);
  const second = page(); second.dwell.track('page_seen', { page: 'prices' });
  await clock.go(3 * MINUTE);
  // the screen stays on for 20 minutes without anybody
  await clock.go(20 * MINUTE);
  second.hide();
  await clock.go(HOUR);
  second.show();
  await clock.go(30 * SECOND);
  second.hide();
  await clock.go(MINUTE);
  const left = 9 * MINUTE, next = left + SECOND, gone = next + 23 * MINUTE, back = gone + HOUR;
  assert.deepEqual(seen(), [
    ['app_opened', 0], ['page_seen', 1], ['app_active', 4 * MINUTE + 1], ['app_active', 8 * MINUTE + 1], ['app_closed', left],
    ['page_seen', next], ['app_active', next + 4 * MINUTE], ['app_closed', gone],
    ['app_opened', back], ['app_closed', back + 30 * SECOND],
  ]);
  const all = [...server.events.values()];
  assert.equal(new Set(all.map(e => e.session)).size, 2); assert.equal(new Set(all.map(e => e.visitor)).size, 1);
  for (const e of all) assert.equal(server.corrected.get(e.event_id), e.ts);
});

test('a page that opens in the background is not in front', async () => {
  const { clock, page, seen } = site(), one = page(false);
  one.dwell.setConsent(true); await settle(); await clock.go(HOUR);
  assert.deepEqual(seen(), []);
  one.show(); await clock.go(MINUTE);
  assert.deepEqual(seen(), [['app_opened', HOUR]]);
});

test('switching between two tabs, and two windows side by side, is one stay', async () => {
  const { clock, page, seen } = site(), a = page(); a.dwell.setConsent(true); await settle();
  await clock.go(MINUTE);
  const b = page(); // side by side with the first
  await clock.go(MINUTE); b.happen('keydown'); a.happen('keydown');
  a.hide(); await clock.go(MINUTE); a.show(); await clock.go(MINUTE);
  for (let i = 0; i < 4; i++) { a.hide(); b.show(); await clock.go(5 * SECOND); b.hide(); a.show(); await clock.go(5 * SECOND); }
  assert.deepEqual(seen().filter(([name]) => name === 'app_opened'), [['app_opened', 0]]);
  b.hide(); a.hide(); await clock.go(MINUTE);
  assert.equal(seen().at(-1)![0], 'app_closed');
});

test('a page that stayed open: the first input after a visit has ended starts the next one', async () => {
  const { clock, page, seen } = site(), one = page(); one.dwell.setConsent(true); await settle();
  await clock.go(45 * MINUTE);
  one.happen('pointermove'); one.happen('pointermove'); await clock.go(MINUTE); one.hide(); await clock.go(MINUTE);
  assert.deepEqual(seen(), [['app_opened', 0], ['app_active', 4 * MINUTE], ['app_opened', 45 * MINUTE], ['app_closed', 46 * MINUTE]]);
  // A break within the visit is no new opening, also when the browser only says again that the page is visible.
  one.show(); await clock.go(20 * MINUTE); one.happen('pageshow'); await clock.go(5 * MINUTE);
  assert.deepEqual(seen().slice(4), [['app_opened', 47 * MINUTE], ['app_active', 51 * MINUTE], ['app_active', 67 * MINUTE], ['app_active', 71 * MINUTE]]);
});

test('only a person is input: a page that scrolls by itself is not', async () => {
  const { clock, page, seen } = site(), one = page(); one.dwell.setConsent(true); await settle();
  for (let i = 0; i < 20; i++) { await clock.go(MINUTE); one.happen('scroll'); }
  assert.equal(seen().filter(([name]) => name === 'app_active').length, 1);
  one.happen('wheel'); await clock.go(MINUTE);
  assert.equal(seen().filter(([name]) => name === 'app_active').length, 2);
});

test('the last request of a page, and what the network and other tabs tell it', async () => {
  const { clock, server, store, page } = site(), one = page(), other = page(false);
  one.dwell.setConsent(true); await settle(); one.dwell.track('a');
  one.hide();
  assert.equal(server.of('/v1/batch').at(-1)!.keepalive, true);
  one.show(); await clock.go(SECOND);

  server.down = true; one.dwell.track('b'); await one.dwell.flush(); await settle();
  server.down = false; one.happen('online'); await settle();
  assert.ok(server.names().includes('b'), 'sends as soon as the network is back');

  // The other tab has events of its own in memory. A no here counts there too.
  server.down = true; other.dwell.track('c'); await settle();
  one.dwell.setConsent(false); other.happen('storage', { key: 'dwell.consent' });
  server.down = false; server.asked = [];
  other.dwell.track('d'); other.show(); other.hide(); await clock.go(MINUTE);
  assert.equal(server.of('/v1/batch').length, 0);
  one.dwell.setConsent(true); await settle(); other.show(); other.happen('storage', { key: 'dwell.consent' }); await clock.go(MINUTE);
  assert.equal(server.names().filter(n => n === 'c' || n === 'd').length, 0);

  const asked = server.of('/v1/config').length;
  other.happen('languagechange'); await clock.go(10 * SECOND);
  assert.equal(server.of('/v1/config').length, asked + 1);
  await other.dwell.close(); await one.dwell.close();
  one.happen('pointerdown'); one.show(); await clock.go(HOUR);
  assert.equal(store.get('pages'), null);
});

test('on a server that renders pages nothing happens', async () => {
  const real = globalThis.fetch; let asked = 0;
  globalThis.fetch = (async () => { asked++; throw new Error('no'); }) as typeof fetch;
  try {
    const dwell = createDwell({ url: 'https://dwell.example', appKey: 'app_web', version: '1', controls: { defaults: { a: 1 } } });
    dwell.setConsent(true); await settle(); dwell.track('x'); dwell.identify('x'); dwell.setDetails({ a: 1 }); dwell.reset();
    assert.equal(dwell.feedback('idea', null, 'x'), true); assert.equal(dwell.config.number('a'), 1);
    assert.equal(await dwell.config.refresh(), 'failed');
    await dwell.flush(); await dwell.close(); await settle();
    const { consent, waiting, problem } = await dwell.status();
    assert.deepEqual([consent, waiting, problem, asked], [false, 0, null, 0]);
  } finally { globalThis.fetch = real; }
});

test('a page that closes sends the choice, and no events ahead of it', async () => {
  const { server, page } = site(), one = page();
  server.answer = a => a.path === '/v1/consent' ? new Promise(() => {}) : undefined;
  one.dwell.setConsent(true); await settle(); one.dwell.track('a');
  one.hide();
  assert.equal(server.of('/v1/consent')[0]!.keepalive, true);
  assert.equal(server.of('/v1/batch').length, 0);
});

test('two tabs: a no from elsewhere heard by one stops the other too', async () => {
  const { clock, server, page } = site(), one = page(), other = page(false);
  server.answer = a => a.path === '/v1/consent' ? { status: 200, body: JSON.stringify({ install: a.body.install, refused_purposes: ['analytics'] }) } : undefined;
  one.dwell.setConsent(true); await settle();
  assert.equal((await other.dwell.status()).refusedElsewhere, true);
  const sent = server.of('/v1/batch').length;
  other.dwell.track('a'); await clock.go(HOUR);
  assert.equal(server.of('/v1/batch').length, sent);
});

test('two tabs that both see a sign-out make one new visitor', async () => {
  const { server, store, page } = site();
  page(); // sets the window that the clients below take
  const clock = new FakeClock();
  let who: string | null = token('7');
  const changed: (() => void)[] = [];
  // As Web Locks do: one tab at a time, for each name.
  const locks = new Map<string | undefined, Promise<void>>();
  const alone = (run: () => Promise<void>, what?: string) => {
    const done = (locks.get(what) ?? Promise.resolve()).then(run);
    locks.set(what, done.catch(() => {}));
    return done;
  };
  const tab = () => createDwell({ url: 'https://dwell.example', appKey: 'app_web', version: '1', login: { token: () => who, onChange: f => { changed.push(f); } } }, { clock, store, fetch: server.fetch, random: () => 0, alone, about: () => ({}) });
  const one = tab(); tab();
  one.setConsent(true); await clock.go(0);
  const visitors = new Set<string>(), set = store.set.bind(store);
  store.set = (key, value) => { if (key === 'visitor' && value) visitors.add(value); set(key, value); };
  who = null; for (const f of changed) f(); await clock.go(0);
  who = token('8'); for (const f of changed) f(); await clock.go(0);
  assert.equal(visitors.size, 1);
});

test('the browser of a piece of feedback', () => {
  const agent = (more: string) => `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) ${more}`;
  assert.equal(device(agent('Chrome/141.0.0.0 Safari/537.36')), 'Chrome 141');
  assert.equal(device(agent('Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0')), 'Edge 141');
  assert.equal(device(agent('Version/19.0 Safari/605.1.15')), 'Safari 19');
  assert.equal(device('Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0'), 'Firefox 140');
  assert.equal(device('something'), undefined);
});
