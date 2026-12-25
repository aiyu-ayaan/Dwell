// A known day of use. Overview and Reports count from exactly these events, sessions and times.
import assert from 'node:assert/strict';
import { type FakeServer, type World, HOUR, MINUTE, SECOND, START, settle, test, world } from './fake.ts';

test('a known day of use', async () => {
  const w = world({}, { idle: 5 * MINUTE }), { dwell, clock, server } = w;
  dwell.setConsent(true); await settle();
  // 09:00 reads for 10 minutes with a movement now and then, exports, leaves
  dwell.setInUse(true);
  dwell.track('document_opened');
  for (let i = 0; i < 10; i++) { await clock.go(MINUTE); (dwell as unknown as { touch(): void }).touch(); }
  dwell.track('document_exported', { format: 'pdf' });
  await clock.go(30 * SECOND);
  dwell.setInUse(false);
  // back after 5 minutes: the same visit
  await clock.go(5 * MINUTE);
  dwell.setInUse(true);
  await clock.go(MINUTE);
  dwell.setInUse(false);
  // back after two hours: a new visit. Then the screen stays on for an hour without anybody
  await clock.go(2 * HOUR);
  dwell.setInUse(true);
  await clock.go(HOUR);
  dwell.setInUse(false);
  // something in the background, 40 minutes later: a visit of its own, because the app said so
  await clock.go(40 * MINUTE);
  dwell.track('import_finished');
  await clock.go(HOUR);

  // An event is never at the same time as the one before it, and app_opened is 1 ms before what caused it.
  const back = 15 * MINUTE + 30 * SECOND, second = back + MINUTE + 2 * HOUR, third = second + HOUR + 40 * MINUTE;
  assert.deepEqual(seen(server), [
    ['visit 1', 'app_opened', 0], ['visit 1', 'document_opened', 1], ['visit 1', 'app_active', 4 * MINUTE + 1], ['visit 1', 'app_active', 8 * MINUTE + 1],
    ['visit 1', 'document_exported', 10 * MINUTE], ['visit 1', 'app_closed', 10 * MINUTE + 30 * SECOND],
    ['visit 1', 'app_opened', back], ['visit 1', 'app_closed', back + MINUTE],
    ['visit 2', 'app_opened', second], ['visit 2', 'app_active', second + 4 * MINUTE],
    ['visit 3', 'app_opened', third - 1], ['visit 3', 'import_finished', third],
  ]);
  assert.equal(new Set([...server.events.values()].map(e => e.visitor)).size, 1);
  for (const e of server.events.values()) assert.equal(server.corrected.get(e.event_id), e.ts, 'the server finds the same time');
});

function seen(server: FakeServer) {
  const ids: string[] = [];
  return [...server.events.values()].sort((a, b) => a.ts - b.ts).map(e => { if (!ids.includes(e.session)) ids.push(e.session); return [`visit ${ids.indexOf(e.session) + 1}`, e.name, e.ts - START]; });
}

test('app_opened starts a visit or a stay, and is never there twice for one', async () => {
  const day = async (run: (w: World) => Promise<void>) => { const w = world(); w.dwell.setConsent(true); await settle(); await run(w); await w.clock.go(MINUTE); return seen(w.server); };
  assert.deepEqual(await day(async w => { w.dwell.track('start'); await w.clock.go(40 * MINUTE); w.dwell.setInUse(true); await w.clock.go(MINUTE); w.dwell.setInUse(false); }), [
    ['visit 1', 'app_opened', -1], ['visit 1', 'start', 0], ['visit 2', 'app_opened', 40 * MINUTE], ['visit 2', 'app_closed', 41 * MINUTE],
  ], 'an event at the start, and people come 40 minutes later');
  assert.deepEqual(await day(async w => { w.dwell.setInUse(true); w.dwell.setInUse(false); await w.clock.go(40 * MINUTE); w.dwell.track('sync'); w.dwell.setInUse(true); await w.clock.go(MINUTE); w.dwell.setInUse(false); }), [
    ['visit 1', 'app_opened', 0], ['visit 1', 'app_closed', 1], ['visit 2', 'app_opened', 40 * MINUTE - 1], ['visit 2', 'sync', 40 * MINUTE], ['visit 2', 'app_closed', 41 * MINUTE],
  ], 'an event directly before the app comes back');
  assert.deepEqual(await day(async w => { w.dwell.setInUse(true); await w.clock.go(MINUTE); w.dwell.setInUse(false); await w.clock.go(5 * SECOND); w.dwell.setInUse(true); w.dwell.setInUse(true); await w.clock.go(MINUTE); w.dwell.setInUse(false); await w.clock.go(20 * SECOND); w.dwell.setInUse(true); }), [
    ['visit 1', 'app_opened', 0], ['visit 1', 'app_closed', MINUTE], ['visit 1', 'app_closed', 2 * MINUTE + 5 * SECOND], ['visit 1', 'app_opened', 2 * MINUTE + 25 * SECOND],
  ], 'a short look at something else');
  assert.deepEqual(await day(async w => { w.dwell.setInUse(true); await w.clock.go(2 * MINUTE); w.dwell.setConsent(true); await settle(); }), [['visit 1', 'app_opened', 0]], 'saying yes again is no new stay');
});

test('events in the same moment keep their order, and a clock that jumps is not followed', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.setInUse(true);
  for (let i = 0; i < 25; i++) w.dwell.track('step', { i });
  await w.clock.go(MINUTE);
  const all = [...w.server.events.values()];
  assert.deepEqual(all.map(e => e.ts - START), all.map((_, i) => i));
  const corrected = all.map(e => w.server.corrected.get(e.event_id)!);
  assert.deepEqual(corrected, [...corrected].sort((a, b) => a - b)); assert.equal(new Set(corrected).size, all.length);
  assert.ok(w.server.of('/v1/batch').every(a => a.body.events.every((e: { ts: number }) => a.body.sent_at >= e.ts)), 'no event is younger than its request');
  w.clock.time -= HOUR / 4;
  w.dwell.track('back'); await w.clock.go(MINUTE);
  assert.equal([...w.server.events.values()].find(e => e.name === 'back')!.ts, START + MINUTE - HOUR / 4);
});

test('a restart within 30 minutes goes on with the same visit, and signing out starts another person', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle(); w.dwell.track('a');
  await w.clock.go(29 * MINUTE);
  const later = w.again({ version: '1.1.0' });
  later.track('b');
  await w.clock.go(31 * MINUTE);
  later.track('c');
  later.reset();
  await w.clock.go(HOUR);
  const all = [...w.server.events.values()];
  assert.equal(all.some(e => e.name === 'app_active'), false, 'nobody said that the app is in use');
  assert.deepEqual(all.map(e => [e.name, e.version]), [['app_opened', '1.0.0'], ['a', '1.0.0'], ['b', '1.1.0'], ['app_opened', '1.1.0'], ['c', '1.1.0']]);
  assert.equal(new Set(all.map(e => e.session)).size, 2);
  assert.equal(new Set(all.map(e => e.visitor)).size, 1, 'signing out alone makes no new person');
});
