// Following the login of the app, apart from the shared cases.
import assert from 'node:assert/strict';
import { MINUTE, settle, test, token, world } from './fake.ts';

test('consent straight after the start: the login is asked at once', async () => {
  const w = world({ login: () => token('7') });
  w.dwell.setConsent(true);
  await settle();
  assert.equal(w.server.of('/v1/identify').length, 1);
});
