// The file of the Electron main process, and pages that reach it over the bridge.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { appendFileSync, cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { type Server, createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { connectDwell } from '../src/bridge.ts';
import { FileStore, createDwell } from '../src/node.ts';
import { type Row, type Store } from '../src/store.ts';
import { MINUTE, SECOND, settle, token, world } from './fake.ts';

const folders: string[] = [];
const folder = () => { const f = mkdtempSync(join(tmpdir(), 'dwell-')); folders.push(f); return f; };
after(() => folders.forEach(f => rmSync(f, { recursive: true, force: true })));
const row = (id: string): Row => ({ id, name: id, ts: 1, forward: 1, run: 'r', text: `{"é":"${id}"}`, size: 12 });
const ids = async (s: Store) => (await s.first(1e6, 1e9)).map(r => r.id);

test('a process killed at any byte of the file loses at most the change it was writing', async () => {
  const f = folder(), file = join(f, 'dwell.log'), store = new FileStore(f), steps: { size: number; ids: string[]; items: number; install: string | null }[] = [];
  const step = async () => steps.push({ size: readFileSync(file).length, ids: await ids(store), items: (await store.items()).length, install: store.get('install') });
  await step();
  store.set('install', 'i'); await step();
  for (const id of ['a', 'b', 'c']) { await store.add(row(id)); await step(); }
  await store.put({ id: 'f', feedback: { version: '1', kind: 'idea', score: null, message: 'x\ny' } }); await step();
  await store.remove(['a', 'b'], 1); await step();
  await store.add(row('d')); await step();
  const whole = readFileSync(file);
  assert.ok(whole.length > 500);
  for (let cut = steps[0]!.size; cut <= whole.length; cut++) {
    const g = folder();
    writeFileSync(join(g, 'dwell.log'), whole.subarray(0, cut));
    const again = new FileStore(g), was = steps.findLast(s => s.size - 1 <= cut)!; // the line is whole without its end
    assert.deepEqual([await ids(again), (await again.items()).length, again.get('install')], [was.ids, was.items, was.install], `cut at ${cut}`);
    await again.add(row('next')); again.close();
    assert.deepEqual(await ids(new FileStore(g)), [...was.ids, 'next']);
    rmSync(g, { recursive: true });
  }
});

test('damage in the middle costs one change, and the file does not grow for ever', async () => {
  const f = folder(), file = join(f, 'dwell.log'), store = new FileStore(f);
  for (const id of ['a', 'b', 'c']) await store.add(row(id));
  const text = readFileSync(file, 'utf8');
  store.close();
  writeFileSync(file, text.replace('"name":"b"', '"name":"X"')); appendFileSync(file, 'rubbish');
  const again = new FileStore(f);
  assert.deepEqual(await ids(again), ['a', 'c']);
  assert.equal((await again.waiting()).lost.invalid, 1, 'the half line at the end was never whole and is not counted');
  const big = 'x'.repeat(5000);
  for (let i = 0; i < 1000; i++) again.set('key', big + i);
  assert.ok(readFileSync(file).length < 1_100_000);
  again.close();
});

test('a damaged end of a line does not take the next one along', async () => {
  const f = folder(), file = join(f, 'dwell.log'), store = new FileStore(f);
  for (const id of ['a', 'b', 'c']) await store.add(row(id));
  const bytes = readFileSync(file);
  store.close();
  bytes[bytes.indexOf(10, bytes.indexOf('"name":"a"'))] = 0; // the end of the line of "a"
  writeFileSync(file, bytes);
  const again = new FileStore(f);
  assert.deepEqual([await ids(again), (await again.waiting()).lost.invalid], [['b', 'c'], 1]);
  again.close();
});

test('a refusal is on the disk before the call returns', async () => {
  const f = folder(), dwell = createDwell({ folder: f, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' });
  dwell.setConsent(true); dwell.track('one'); dwell.setConsent(false);
  const g = folder(); cpSync(f, g, { recursive: true }); rmSync(join(g, 'dwell.lock')); // what a kill in this moment leaves behind
  const next = createDwell({ folder: g, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' });
  next.track('two');
  const { consent, waiting } = await next.status();
  assert.deepEqual([consent, waiting], [false, 0]);
  await Promise.all([dwell.close(), next.close()]);
});

test('a refusal in a second process wins, also after a restart', async () => {
  const f = folder(), open = () => createDwell({ folder: f, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' }), first = open();
  first.setConsent(true); first.track('one');
  const second = open();
  assert.equal((await second.status()).consent, true);
  second.setConsent(false);
  first.track('two');
  assert.deepEqual([(await first.status()).consent, (await first.status()).waiting], [false, 0]);
  await Promise.all([first.close(), second.close()]);
  const next = open();
  assert.equal((await next.status()).consent, false);
  next.setConsent(true); next.track('three');
  assert.deepEqual([(await next.status()).consent, (await next.status()).waiting], [true, 2]);
  await next.close();
});

test('a no and then a yes in a second process: what waited before the no is gone, what comes after the yes stays', async () => {
  const f = folder(), open = () => createDwell({ folder: f, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' }), first = open(), second = open();
  first.setConsent(true); first.track('before');
  second.setConsent(false); second.setConsent(true);
  assert.equal((await first.status()).waiting, 0);
  first.track('after');
  assert.deepEqual([(await first.status()).consent, (await first.status()).waiting], [true, 2]);
  second.setConsent(false); first.setConsent(true); // the owner has not looked in between
  assert.equal((await first.status()).waiting, 0);
  first.track('again'); second.setConsent(false); second.setConsent(true);
  await second.close();
  cpSync(f, `${f}-killed`, { recursive: true }); rmSync(join(`${f}-killed`, 'dwell.lock')); await first.close();
  const next = createDwell({ folder: `${f}-killed`, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' });
  assert.deepEqual([(await next.status()).consent, (await next.status()).waiting], [true, 0]);
  await next.close(); rmSync(`${f}-killed`, { recursive: true });
});

test('http to the own computer uses no proxy', async () => {
  let proxied = 0, direct = 0;
  const count = (run: () => void) => new Promise<Server>(done => { const s = createServer((_, response) => { run(); response.writeHead(204).end(); }).on('connect', (_, socket) => { run(); socket.end(); }).listen(0, '127.0.0.1', () => done(s)); });
  const [proxy, own] = await Promise.all([count(() => proxied++), count(() => direct++)]), port = (s: Server) => (s.address() as { port: number }).port;
  const child = spawn(process.execPath, ['--input-type=module', '-e', `
    import { createDwell } from ${JSON.stringify(new URL('../src/node.ts', import.meta.url).href)};
    const dwell = createDwell({ folder: ${JSON.stringify(folder())}, url: 'http://127.0.0.1:${port(own)}', appKey: 'app_x', version: '1' });
    dwell.feedback('rating', 5); await dwell.flush(); await dwell.close();`], { stdio: 'inherit', env: { ...process.env, NODE_USE_ENV_PROXY: '1', HTTP_PROXY: `http://127.0.0.1:${port(proxy)}`, NO_PROXY: '' } });
  await new Promise(done => child.on('exit', done));
  proxy.close(); own.close();
  assert.equal(proxied, 0); assert.ok(direct > 0);
});

test('killed for real while writing: nothing that was kept is lost', async () => {
  const f = folder(), child = spawn(process.execPath, ['--input-type=module', '-e', `
    import { createDwell } from ${JSON.stringify(new URL('../src/node.ts', import.meta.url).href)};
    const dwell = createDwell({ folder: ${JSON.stringify(f)}, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' });
    dwell.setConsent(true);
    for (let i = 0; ; i++) { dwell.track('step', { i }); if (i % 100 === 0) { process.stdout.write(i + '\\n'); await new Promise(r => setImmediate(r)); } }`], { stdio: ['ignore', 'pipe', 'inherit'] });
  let told = 0;
  child.stdout.on('data', data => { told = Number(String(data).trim().split('\n').at(-1)); if (told >= 2000) child.kill('SIGKILL'); });
  await new Promise(done => child.on('exit', done));
  const store = new FileStore(f), rows = (await store.first(1e6, 1e9)).filter(r => r.name === 'step').map(r => JSON.parse(r.text).props.i as number);
  assert.ok(store.saved, 'the folder of a process that is gone is free');
  assert.ok(rows.length > told);
  assert.deepEqual(rows, rows.map((_, i) => i));
  store.close();
});

test('a second client on the same folder works from memory with the same install', async () => {
  const f = folder(), open = () => createDwell({ folder: f, url: 'http://127.0.0.1:1', appKey: 'app_x', version: '1' }), first = open();
  first.setConsent(true); first.track('one');
  await first.flush(); // makes the install
  const install = new FileStore(f).get('install'), second = open();
  assert.ok(install);
  const status = await second.status();
  assert.deepEqual([status.saved, status.waiting], [false, 0]); assert.match(status.problem!, /another process/);
  await Promise.all([first.close(), second.close()]);
  assert.equal((await open().status()).saved, true, 'closing gives the folder back');
  assert.equal(createDwell({ folder: join(f, 'dwell.log', 'x'), url: 'x', appKey: '', version: '' }).feedback('rating', 5), true, 'a folder that cannot be made');
});

test('over a real connection, with the server going away in between', async () => {
  const got = new Set<string>();
  let cut = true;
  const server = createServer(async (request, response) => {
    let text = ''; for await (const part of request) text += part;
    const body = JSON.parse(text);
    if (request.url === '/v1/consent') return void response.setHeader('content-type', 'application/json').end(JSON.stringify({ install: body.install, refused_purposes: [] }));
    if (request.url !== '/v1/batch') return void response.writeHead(302, { location: '/login' }).end();
    for (const e of body.events) got.add(e.event_id);
    if (cut) { cut = false; return void request.socket.destroy(); }
    assert.equal(request.headers['x-app-key'], 'app_x');
    response.end(JSON.stringify({ batch: body.batch, accepted: body.events.length, refused: [] }));
  });
  await new Promise<void>(done => server.listen(0, '127.0.0.1', done));
  const f = folder(), { port } = server.address() as { port: number };
  const dwell = createDwell({ folder: f, url: `http://127.0.0.1:${port}`, appKey: 'app_x', version: '1' });
  dwell.setConsent(true); dwell.setInUse(true);
  for (let i = 0; i < 700; i++) dwell.track('step', { i });
  await dwell.flush();
  assert.equal((await dwell.status()).waiting, 701);
  await dwell.close(); // its last attempt gets through
  assert.equal(got.size, 702);
  const next = createDwell({ folder: f, url: `http://127.0.0.1:${port}`, appKey: 'app_x', version: '1' });
  assert.equal((await next.status()).waiting, 0);
  await next.close(); server.close();
});

test('a page behind the bridge has the same functions, and wrong calls give an error value', async () => {
  const w = world({ controls: { defaults: { colour: 'red' } } });
  w.server.values = { limit: 3 };
  await w.clock.go(0);
  // What IPC does to a message.
  const page = await connectDwell(async (method, args) => structuredClone(await w.dwell.call(method, structuredClone(args)))), told: string[][] = [];
  page.config.onChange(keys => told.push(keys));
  assert.deepEqual([page.config.text('colour'), page.config.number('limit', 1), page.config.info().waiting], ['red', 1, true]);
  assert.equal(await page.config.apply(), true);
  assert.deepEqual([page.config.number('limit', 1), told], [3, [['limit']]]);
  assert.equal(await page.config.refresh(), 'waiting');
  page.setConsent(true); page.setInUse(true); page.track('from_page', { a: 1 }); page.track('no_props'); page.identify(token('7')); page.setDetails({ plan: 'pro' });
  assert.deepEqual([page.feedback('idea', null, 'Hello'), page.feedback('idea', null, ' ')], [true, false]);
  await page.flush(); await w.clock.go(10 * SECOND);
  assert.deepEqual(w.server.names(), ['app_opened', 'from_page', 'no_props']);
  assert.equal(w.server.feedback.size, 1);
  assert.deepEqual(w.server.of('/v1/config').at(-1)!.body.details, { plan: 'pro' });
  page.reset(); assert.equal((await page.status()).consent, true);
  for (const [method, args] of [['nope', []], ['track', [1]], ['track', 'x'], ['setConsent', ['yes']], [null, null], ['setDetails', [[]]]] as const) assert.equal(typeof (await w.dwell.call(method, args) as { error: string }).error, 'string', String(method));
  assert.equal(await w.dwell.call('feedback', []), false);
  await page.close();

  const dead = await connectDwell(() => Promise.reject(new Error('gone')));
  dead.track('x'); assert.equal(dead.config.bool('a', true), true); assert.equal(await dead.config.refresh(), 'failed'); assert.equal((await dead.status()).saved, false);
  await dead.close();
});

test('two tabs: one sends at a time, nothing twice, nothing left', async () => {
  let turn = Promise.resolve(), inside = 0;
  const alone = (run: () => Promise<void>) => turn = turn.then(async () => { assert.equal(++inside, 1); await run(); inside--; });
  const w = world({}, { alone }), other = w.again();
  w.dwell.setConsent(true);
  w.server.answer = () => new Promise(done => setImmediate(() => done(undefined)));
  for (let i = 0; i < 60; i++) (i % 2 ? other : w.dwell).track('step', { i });
  await w.clock.go(MINUTE); await settle();
  assert.equal(w.server.events.size, 61);
  const all = w.server.of('/v1/batch').flatMap(a => a.body.events as { event_id: string }[]);
  assert.equal(all.length, 61);
  assert.equal(new Set([...w.server.events.values()].map(e => e.session)).size, 1);
});
