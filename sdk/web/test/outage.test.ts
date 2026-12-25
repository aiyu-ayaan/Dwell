// What goes wrong outside: network, server, clock and the person changing their mind.
import assert from 'node:assert/strict';
import { DAY, HOUR, MINUTE, SECOND, START, settle, test, token, world } from './fake.ts';
import { MemoryStore } from '../src/store.ts';

const YEAR = 365 * DAY;

test('a day without Dwell loses nothing and counts nothing twice', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  w.server.down = true;
  for (let i = 0; i < 24; i++) { for (let k = 0; k < 50; k++) w.dwell.track('step', { i, k }); await w.clock.go(HOUR); }
  assert.ok(w.server.of('/v1/batch').length < 60, 'it does not hammer a server that is down');
  w.server.down = false;
  await w.clock.go(HOUR);
  assert.equal(w.server.names().filter(n => n === 'step').length, 1200);
  assert.ok(w.server.of('/v1/batch').every(a => a.body.events.length <= 500));
  assert.equal((await w.dwell.status()).waiting, 0);
});

test('the connection is cut after the server saved the batch: counted once', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('paid');
  let cuts = 3;
  w.server.answer = a => a.path === '/v1/batch' && cuts-- > 0 ? 'cut' : undefined;
  await w.clock.go(5 * MINUTE);
  const all = w.server.of('/v1/batch');
  assert.equal(all.length, 4);
  assert.equal(new Set(all.map(a => JSON.stringify(a.body.events))).size, 1);
  assert.deepEqual(w.server.names(), ['app_opened', 'paid']);
});

test('one request at a time, and 30 seconds at most', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('one');
  w.server.answer = a => a.path === '/v1/batch' ? new Promise(done => a.signal.addEventListener('abort', () => done(undefined))) : undefined;
  void w.dwell.flush(); await settle();
  for (let i = 0; i < 30; i++) w.dwell.track('more');
  await w.clock.go(29 * SECOND);
  assert.equal(w.server.of('/v1/batch').length, 1);
  await w.clock.go(SECOND);
  assert.match((await w.dwell.status()).problem!, /cannot be reached/);
  w.server.answer = undefined;
  await w.clock.go(5 * SECOND);
  assert.equal(w.server.events.size, 32);
});

test('an answer that never ends is not read to its end', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('one');
  w.server.answer = a => ({ status: 200, body: JSON.stringify({ batch: a.body.batch, rest: 'x'.repeat(1_100_000) }) });
  await w.dwell.flush();
  assert.equal((await w.dwell.status()).waiting, 2);
});

test('a full queue: the oldest go, and the number reported is the real one', async () => {
  const max = 20_000, w = world({}, { store: new MemoryStore(max) });
  w.dwell.setConsent(true); await settle(); w.dwell.setInUse(true);
  w.server.down = true;
  w.dwell.feedback('idea', null, 'Keep me'); w.dwell.identify(token('7'));
  for (let i = 0; i < 300; i++) w.dwell.track('step', { i });
  await settle();
  const { waiting, dropped, messages } = await w.dwell.status();
  assert.equal(waiting + dropped.full, 301); assert.equal(messages, 2);
  w.server.down = false;
  await w.clock.go(MINUTE);
  const got = [...w.server.events.values()], steps = got.filter(e => e.name === 'step');
  assert.equal(steps.at(-1)!.props.i, 299);
  assert.equal(steps.length, waiting);
  assert.deepEqual(got.filter(e => e.name === 'events_dropped').map(e => e.props), [{ full: 301 - waiting, refused: 0, invalid: 0 }]);
  assert.equal(w.server.feedback.size, 1); assert.equal(w.server.links.length, 1);
  const order = w.server.asked.filter(a => a.path !== '/v1/config').map(a => a.path);
  assert.ok(order.indexOf('/v1/batch') > order.lastIndexOf('/v1/feedback') && order.indexOf('/v1/batch') > order.lastIndexOf('/v1/identify'), 'links and feedback first');
});

test('lost events that nobody could report yet survive a restart', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  w.server.down = true;
  w.dwell.track(''); w.dwell.track('good'); await settle();
  w.server.down = false;
  w.again().setInUse(true);
  await w.clock.go(MINUTE);
  assert.deepEqual([...w.server.events.values()].find(e => e.name === 'events_dropped')?.props, { full: 0, refused: 0, invalid: 1 });
});

test('a clock that is a year behind and then corrected', async () => {
  const w = world();
  w.server.real = () => real;
  let real = START;
  w.clock.time = START - YEAR;
  w.dwell.setConsent(true); await settle(); w.server.down = true;
  w.dwell.track('before');
  await w.clock.go(10 * SECOND); real += 10 * SECOND;
  w.clock.time = real; // corrected
  w.dwell.track('after');
  w.server.down = false;
  await w.dwell.flush(); await settle();
  const batches = w.server.of('/v1/batch').filter(a => a.at === real);
  assert.equal(batches.length, 2, 'different clocks never share a batch');
  const time = (name: string) => { const e = [...w.server.events.values()].find(x => x.name === name)!; return [e.ts, w.server.corrected.get(e.event_id)]; };
  assert.deepEqual(time('before'), [START - YEAR, START]);
  assert.deepEqual(time('after'), [real, real]);
});

test('a clock set back a year while events wait', async () => {
  const w = world();
  w.server.real = () => START + 20 * SECOND;
  w.dwell.setConsent(true); await settle();
  w.dwell.track('before');
  await w.clock.go(10 * SECOND);
  w.clock.time -= YEAR;
  w.dwell.track('during');
  await w.clock.go(10 * SECOND);
  await w.dwell.flush(); await settle();
  const time = (name: string) => w.server.corrected.get([...w.server.events.values()].find(x => x.name === name)!.event_id);
  assert.equal(time('before'), START); assert.equal(time('during'), START + 10 * SECOND);
});

test('a computer that slept with events waiting, in a browser whose clock stands still', async () => {
  const w = world({}, { sleep: 7 * DAY });
  w.dwell.setConsent(true); await settle(); w.dwell.track('before');
  w.clock.sleep(8 * HOUR);
  await w.dwell.flush(); await settle();
  assert.deepEqual([...w.server.corrected.values()], [START - 1, START]);
});

test('a wrong key: once a day, until the key works', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('one');
  w.server.answer = () => ({ status: 401 });
  await w.clock.go(3 * DAY - HOUR);
  assert.equal(w.server.of('/v1/batch').length, 3);
  assert.match((await w.dwell.status()).problem!, /app key/);
  await w.dwell.flush(); await settle();
  assert.equal(w.server.of('/v1/batch').length, 3, 'flush does not end a wait that the server asked for');
  w.server.answer = undefined;
  await w.clock.go(DAY);
  assert.deepEqual(w.server.names(), ['app_opened', 'one']);
});

test('an update with a working key sends what waited', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('one');
  w.server.answer = a => a.headers.get('x-app-key') === 'app_new' ? undefined : { status: 401 };
  await w.clock.go(MINUTE);
  w.again({ appKey: 'app_new' });
  await w.clock.go(0);
  assert.deepEqual(w.server.names(), ['app_opened', 'one']);
  assert.equal(new Set(w.server.asked.map(a => a.body.install)).size, 1);
});

test('without consent nothing is kept or sent, and controls and feedback work', async () => {
  const w = world();
  w.dwell.setInUse(true); w.dwell.track('one'); w.dwell.identify(token('7'));
  w.dwell.feedback('rating', 5);
  await w.clock.go(HOUR);
  assert.deepEqual([...new Set(w.server.asked.map(a => a.path))].sort(), ['/v1/config', '/v1/feedback']);
  assert.equal(w.store.get('visitor'), null);
  assert.equal((await w.dwell.status()).waiting, 0);
});

test('consent withdrawn while a request is on its way', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('one'); w.dwell.identify(token('7'));
  w.dwell.feedback('idea', null, 'Stays');
  w.server.answer = a => a.path === '/v1/config' ? undefined : new Promise(done => setImmediate(() => done({ status: 500 })));
  void w.dwell.flush(); await settle();
  w.dwell.setConsent(false);
  await settle();
  const { waiting, messages, dropped, consent } = await w.dwell.status();
  assert.deepEqual([waiting, messages, consent], [0, 2, false]); // the feedback and the no
  assert.deepEqual(dropped, { full: 0, refused: 0, invalid: 0 });
  w.server.answer = undefined;
  w.dwell.track('two');
  await w.clock.go(HOUR);
  assert.equal(w.server.events.size, 0); assert.equal(w.server.feedback.size, 1);
  assert.equal(w.again().config.all() && w.store.get('consent'), '0', 'remembered');
});

test('signing out while events wait: they stay with the person they belong to', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.server.down = true;
  w.dwell.identify(token('7')); w.dwell.track('mine');
  await settle();
  w.dwell.reset(); w.dwell.track('theirs'); w.dwell.identify(token('8'));
  await settle();
  w.server.down = false;
  await w.clock.go(MINUTE);
  const [mine, theirs] = ['mine', 'theirs'].map(n => [...w.server.events.values()].find(e => e.name === n)!);
  assert.notEqual(mine!.visitor, theirs!.visitor); assert.notEqual(mine!.session, theirs!.session);
  assert.deepEqual(new Set(w.server.links), new Set([mine!.visitor, theirs!.visitor]));
  assert.equal(new Set(w.server.of('/v1/batch').map(a => a.body.install)).size, 1);
});

test('identify: nothing the second time, a new visitor for somebody else', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  w.dwell.identify(token('7')); await settle();
  w.dwell.identify(token('7')); w.again().identify(token('7')); await settle();
  assert.equal(w.server.links.length, 1);
  w.dwell.track('a'); w.dwell.identify(token('8')); w.dwell.track('b');
  await w.clock.go(MINUTE);
  const visitor = (n: string) => [...w.server.events.values()].find(e => e.name === n)!.visitor;
  assert.deepEqual(w.server.links, [visitor('a'), visitor('b')]);
});

test('identify: a second 409 drops the link, and so does one for a visitor that is gone', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  w.server.answer = a => a.path === '/v1/identify' ? { status: 409 } : undefined;
  w.dwell.identify(token('7'));
  await w.clock.go(HOUR);
  assert.equal(w.server.of('/v1/identify').length, 2);
  w.server.down = true;
  w.dwell.identify(token('9')); await settle(); w.dwell.reset();
  w.server.down = false;
  await w.clock.go(HOUR);
  assert.equal(w.server.of('/v1/identify').length, 4);
  assert.equal((await w.dwell.status()).messages, 0);
});

test('back_off ends early when the app comes to the front, a wait does not', async () => {
  for (const [status, tries] of [[500, 2], [503, 1]] as const) {
    const w = world();
    w.dwell.setConsent(true); await settle();
    w.dwell.setInUse(true); w.dwell.track('one');
    w.server.answer = a => a.path === '/v1/batch' ? { status, headers: { 'retry-after': '600' } } : undefined;
    await w.dwell.flush(); await settle();
    const n = w.server.of('/v1/batch').length;
    w.dwell.setInUse(false); await settle();
    w.dwell.setInUse(true); await settle();
    assert.equal(w.server.of('/v1/batch').length, n + tries - 1);
  }
});

test('an address without https sends nothing and says why', async () => {
  for (const [url, good] of [['http://dwell.example', false], ['nonsense', false], ['http://localhost:18080/', true], ['http://127.0.0.1:1', true], ['https://dwell.example/dwell/', true]] as const) {
    const w = world({ url });
    w.dwell.setConsent(true); await settle(); w.dwell.track('one');
    await w.dwell.flush(); await settle();
    assert.equal(w.server.asked.length > 0, good, url);
    assert.equal((await w.dwell.status()).problem === null, good);
  }
});

test('nothing throws, whatever comes in', async () => {
  const w = world(), circle: Record<string, unknown> = {}; circle.self = circle;
  const { dwell } = w as unknown as { dwell: Record<string, (...a: unknown[]) => unknown> };
  dwell.setConsent!(true);
  for (const bad of [undefined, null, 1, 'x', [], {}, circle, 10n, Symbol('x')]) for (const name of ['track', 'identify', 'feedback', 'setDetails', 'setInUse']) { dwell[name]!(bad); dwell[name]!('ok', bad, bad); }
  w.dwell.track('half an emoji', { text: '😀'.slice(0, 1), path: 'C:\\ud83d' });
  await w.dwell.flush(); await settle();
  const e = [...w.server.events.values()].find(x => x.name === 'half an emoji')!;
  assert.deepEqual(e.props, { text: '\ufffd', path: 'C:\\ud83d' });
});

test('lost events are reported after a receipt, and only while somebody uses the app', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.setInUse(true); w.dwell.track(''); await settle();
  w.server.answer = a => a.path !== '/v1/batch' ? undefined : a.body.events.length > 1 ? { status: 413 } : { status: 500 };
  w.dwell.track('a'); await w.dwell.flush(); await settle();
  assert.equal((await w.dwell.status()).dropped.invalid, 1, 'a smaller batch is no receipt');
  w.server.answer = undefined;
  w.dwell.setInUse(false);
  await w.clock.go(5 * MINUTE);
  assert.deepEqual(w.server.names(), ['app_opened', 'a', 'app_closed']);
  w.dwell.setInUse(true);
  await w.clock.go(MINUTE);
  assert.deepEqual(w.server.names().slice(3), ['app_opened', 'events_dropped']);
});

test('a problem goes away when the same thing works again', async () => {
  const w = world(), problem = async () => (await w.dwell.status()).problem;
  w.dwell.setConsent(true); await settle();
  w.dwell.track(''); w.dwell.track('good'); await settle();
  assert.match((await problem())!, /was not kept/);
  await w.dwell.flush(); await settle();
  assert.equal(await problem(), null);
  w.server.answer = a => a.path === '/v1/identify' ? { status: 403 } : undefined;
  w.dwell.identify(token('7')); await settle();
  w.dwell.track('more'); await w.dwell.flush(); await settle();
  assert.match((await problem())!, /token/, 'events that arrive do not make a sign-in');
  w.server.answer = undefined;
  w.dwell.identify(token('7')); await settle();
  assert.equal(await problem(), null);
});

test('feedback: judged as it is sent, without the spaces around it, and refused after the end', async () => {
  const w = world();
  assert.equal(w.dwell.feedback('idea', null, `  ${'x'.repeat(5000)}\n`), true);
  await settle();
  assert.equal(([...w.server.feedback.values()][0] as { message: string }).message, 'x'.repeat(5000));
  await w.dwell.close();
  assert.equal(w.dwell.feedback('idea', null, 'late'), false);
});

async function sentVersion(version: unknown) {
  const w = world({ version: version as string }); w.dwell.setConsent(true); await settle(); w.dwell.track('a'); await w.clock.go(MINUTE);
  return w.server.of('/v1/batch')[0]!.body.events[0].version;
}
test('a version over 50 letters is cut, so its events arrive', async () => {
  for (const version of [undefined, null]) assert.equal(await sentVersion(version), '', 'an app that gives none');
  const w = world({ version: 'v'.repeat(60) });
  w.dwell.setConsent(true); await settle(); w.dwell.track('a'); w.dwell.feedback('rating', 5);
  await w.clock.go(MINUTE);
  assert.deepEqual([...w.server.events.values()].map(e => e.version.length), [50, 50]);
  assert.equal(w.server.feedback.size, 1);
});

test('before consent nothing is counted as lost either', async () => {
  const w = world();
  w.dwell.track(''); w.dwell.track('x', { deep: 1n });
  assert.deepEqual((await w.dwell.status()).dropped, { full: 0, refused: 0, invalid: 0 });
});

test('sending that fails in an unexpected way waits before the next try', async () => {
  let tries = 0;
  const w = world({}, { alone: () => { tries++; return Promise.reject(new DOMException('no', 'SecurityError')); } });
  w.dwell.setConsent(true); await settle(); w.dwell.track('a');
  await w.clock.go(MINUTE);
  assert.ok(tries > 0 && tries < 6, `${tries} tries in a minute`);
});

test('a page that goes away sends one last request that outlives it, at most 60 KB', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.setInUse(true);
  await w.dwell.flush(); await settle();
  w.server.asked = [];
  for (let i = 0; i < 15; i++) w.dwell.track('big', { text: 'x'.repeat(7000) });
  w.dwell.setInUse(false);
  const [last] = w.server.of('/v1/batch');
  assert.ok(last, 'made at once, without waiting for storage');
  assert.equal(last.keepalive, true);
  const size = JSON.stringify(last.body).length;
  assert.ok(size > 50_000 && size <= 60_000, String(size));
  await settle();
  assert.equal(w.server.names().filter(n => n === 'big').length, 15, 'the rest follows when the page is still there');
  assert.equal(w.server.of('/v1/batch').slice(1).some(a => a.keepalive), false);
});
