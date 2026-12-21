import assert from 'node:assert/strict';
import { test } from 'node:test';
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
