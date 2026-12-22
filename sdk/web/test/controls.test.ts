import assert from 'node:assert/strict';
import { test } from 'node:test';
import { connectDwell } from '../src/bridge.ts';
import { MINUTE, SECOND, settle, world } from './fake.ts';

test('new values wait for the next start, or for apply()', async () => {
  const w = world({ controls: { defaults: { colour: 'red', limit: 5 } } }), { config } = w.dwell, told: string[][] = [];
  config.onChange(() => { throw new Error('a listener of the app'); });
  const stop = config.onChange(keys => told.push(keys)), log = console.error;
  console.error = () => {};
  w.server.values = { colour: 'blue', limit: 5 };
  await w.clock.go(0);
  assert.deepEqual([config.text('colour'), config.text('colour', 'green'), config.source('colour'), config.info().waiting], ['red', 'green', 'default', true]);
  assert.equal(await config.apply(), true);
  assert.deepEqual([config.text('colour', 'green'), config.source('colour'), config.source('x'), config.info().waiting], ['blue', 'server', 'none', false]);
  assert.deepEqual(config.all(), { colour: 'blue', limit: 5 });
  assert.deepEqual(told, [['colour']], 'a value that stays the same is not a change');
  assert.equal(await config.apply(), false);
  stop(); console.error = log;
  assert.equal(w.again().config.text('colour'), 'blue', 'the next start has them at once');
});

test('at_once, and what refresh says', async () => {
  const w = world({ controls: { apply: 'at_once' } }), { config } = w.dwell;
  assert.equal(await config.refresh(), 'same');
  w.server.values = { a: 1 };
  assert.equal(await config.refresh(), 'waiting', 'at most once in 10 seconds');
  await w.clock.go(10 * SECOND);
  assert.equal(await config.refresh(), 'changed');
  assert.equal(config.number('a'), 1);
  await w.clock.go(10 * SECOND);
  assert.equal(await config.refresh(), 'same');
  await w.clock.go(10 * SECOND);
  w.server.down = true;
  assert.equal(await config.refresh(), 'failed');
  assert.match(config.info().problem!, /cannot be reached/);
  assert.equal(config.number('a'), 1);
  w.server.down = false;
  w.server.answer = () => ({ status: 503, headers: { 'retry-after': '60' } });
  await w.clock.go(10 * SECOND);
  await w.clock.go(20 * SECOND);
  assert.equal(await config.refresh(), 'waiting');
});

test('asks on the interval while in use, after the front, and when a detail changed', async () => {
  const w = world({ controls: { refreshSeconds: 1, details: { plan: 'free' } } }), asks = () => w.server.of('/v1/config').length;
  w.dwell.setDetails({ plan: 'pro', bad: Number.NaN });
  await w.clock.go(0);
  assert.equal(asks(), 1);
  const { install, ...rest } = w.server.of('/v1/config')[0]!.body;
  assert.match(install, /^[0-9a-f]{8}-[0-9a-f]{4}-4/);
  assert.deepEqual([rest.platform, rest.version, rest.details], ['desktop', '1.0.0', { plan: 'pro' }]);
  assert.ok(rest.language && rest.system);
  await w.clock.go(10 * MINUTE);
  assert.equal(asks(), 1, 'nobody uses it');
  w.dwell.setInUse(true); await w.clock.go(0);
  assert.equal(asks(), 2);
  await w.clock.go(2 * MINUTE);
  assert.equal(asks(), 4, 'at least 60 seconds apart');
  w.dwell.setDetails({ plan: 'pro' }); await w.clock.go(10 * SECOND);
  assert.equal(asks(), 4, 'nothing changed');
  w.dwell.setDetails({ plan: 'team' }); await w.clock.go(0);
  assert.equal(asks(), 5);
  w.dwell.setDetails({ plan: 'free' }); await w.clock.go(9 * SECOND);
  assert.equal(asks(), 5);
  await w.clock.go(SECOND);
  assert.equal(asks(), 6);
  await settle();
});

test('the limits of the settings: the interval, the time for one request, the number of details', async () => {
  const asks = (w: ReturnType<typeof world>) => w.server.of('/v1/config').length;
  const debug = world({ controls: { refreshSeconds: 1, debug: true } }); debug.dwell.setInUse(true);
  await debug.clock.go(MINUTE);
  assert.equal(asks(debug), 7, 'each 10 seconds');
  const usual = world(); usual.dwell.setInUse(true);
  await usual.clock.go(30 * MINUTE);
  assert.equal(asks(usual), 3, 'each 15 minutes');
  for (const [timeoutSeconds, ends] of [[undefined, 10], [0, 1], [3, 3], [999, 30]] as const) {
    const w = world({ controls: { timeoutSeconds } });
    w.server.answer = () => new Promise(() => {}); // never
    await w.clock.go(ends * SECOND - 1);
    const { signal } = w.server.of('/v1/config')[0]!;
    assert.equal(signal.aborted, false); await w.clock.go(1); assert.equal(signal.aborted, true, `${timeoutSeconds}`);
  }
  const many = world({ controls: { details: { ...Object.fromEntries(Array.from({ length: 150 }, (_, i) => [`d${i}`, i])), list: [] as never } } });
  await many.clock.go(0);
  assert.equal(Object.keys(many.server.of('/v1/config')[0]!.body.details).length, 100);
});

test('behind the bridge: where a value comes from, and only what the channel can carry', async () => {
  const w = world({ controls: { defaults: { colour: 'red', limit: 5 } } }), { dwell } = w;
  w.server.values = { colour: 'blue' };
  await w.clock.go(0); await dwell.config.apply(); dwell.setConsent(true);
  const page = await connectDwell(async (method, args) => structuredClone(await dwell.call(method, structuredClone(args))));
  assert.deepEqual(['colour', 'limit', 'x'].map(key => page.config.source(key)), ['server', 'default', 'none']);
  const circle: Record<string, unknown> = {}; circle.self = circle;
  page.track('kept', { at: new Date(0), run: () => {}, n: 1 }); page.track('lost', circle); page.track('lost', { n: 1n }); page.track(7 as never);
  page.setDetails({ plan: 'pro', run: (() => {}) as never });
  await w.clock.go(MINUTE);
  assert.deepEqual([...w.server.events.values()].filter(e => e.name === 'kept').map(e => e.props), [{ at: '1970-01-01T00:00:00.000Z', n: 1 }]);
  assert.equal((await page.status()).dropped.invalid, 3);
  assert.deepEqual(w.server.of('/v1/config').at(-1)!.body.details, { plan: 'pro' });
  await page.close();
});
