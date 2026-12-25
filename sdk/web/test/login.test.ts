// Following the login of the app, apart from the shared cases.
import assert from 'node:assert/strict';
import { MINUTE, settle, test, token, world } from './fake.ts';

test('consent straight after the start: the login is asked at once', async () => {
  const w = world({ login: () => token('7') });
  w.dwell.setConsent(true);
  await settle();
  assert.equal(w.server.of('/v1/identify').length, 1);
});

test('an app that first comes to the front late still asks the login', async () => {
  let asked = 0;
  const w = world({ login: () => { asked++; return null; } });
  w.dwell.setConsent(true); await settle();
  await w.clock.go(6 * MINUTE);
  const before = asked;
  w.dwell.setInUse(true); await settle();
  assert.equal(asked, before + 1);
});

test('a number is no sub: the server wants text', async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  w.dwell.identify(token(7)); await settle();
  assert.equal(w.server.of('/v1/identify').length, 0);
  assert.ok((await w.dwell.status()).problem);
});
