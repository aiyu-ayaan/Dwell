// A known day of use. Overview and Reports count from exactly these events, sessions and times.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { HOUR, MINUTE, SECOND, START, world } from './fake.ts';

test('a known day of use', async () => {
  const w = world({}, { idle: 5 * MINUTE }), { dwell, clock, server } = w;
  dwell.setConsent(true);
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

  const seen: [string, string, number][] = [], ids: string[] = [];
  for (const e of [...server.events.values()].sort((a, b) => a.ts - b.ts)) {
    if (!ids.includes(e.session)) ids.push(e.session);
    seen.push([`visit ${ids.indexOf(e.session) + 1}`, e.name, e.ts - START]);
  }
  const back = 15 * MINUTE + 30 * SECOND, second = back + MINUTE + 2 * HOUR, third = second + HOUR + 40 * MINUTE;
  assert.deepEqual(seen, [
    ['visit 1', 'app_opened', 0], ['visit 1', 'document_opened', 0], ['visit 1', 'app_active', 4 * MINUTE], ['visit 1', 'app_active', 8 * MINUTE],
    ['visit 1', 'document_exported', 10 * MINUTE], ['visit 1', 'app_closed', 10 * MINUTE + 30 * SECOND],
    ['visit 1', 'app_opened', back], ['visit 1', 'app_closed', back + MINUTE],
    ['visit 2', 'app_opened', second], ['visit 2', 'app_active', second + 4 * MINUTE],
    ['visit 3', 'app_opened', third], ['visit 3', 'import_finished', third],
  ]);
  assert.equal(new Set([...server.events.values()].map(e => e.visitor)).size, 1);
  for (const e of server.events.values()) assert.equal(server.corrected.get(e.event_id), e.ts, 'the server finds the same time');
});

test('a restart within 30 minutes goes on with the same visit, and signing out starts another person', async () => {
  const w = world();
  w.dwell.setConsent(true); w.dwell.track('a');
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
