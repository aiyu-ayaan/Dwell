// Following the login of the app, apart from the shared cases.
import assert from 'node:assert/strict';
import { connectDwell } from '../src/bridge.ts';
import { firebaseLogin } from '../src/firebase.ts';
import { HOUR, MINUTE, settle, test, token, world } from './fake.ts';

test('consent straight after the start: the login is asked at once', async () => {
  const w = world({ login: () => token('7') });
  w.dwell.setConsent(true);
  await w.clock.go(0);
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

test('the problem of a refused sign-in leaves with the person', async () => {
  const w = world();
  w.server.answer = a => a.path === '/v1/identify' ? { status: 403, body: '{}' } : undefined;
  w.dwell.setConsent(true); await settle();
  w.dwell.identify(token('7')); await settle();
  assert.ok((await w.dwell.status()).problem);
  w.dwell.reset();
  assert.equal((await w.dwell.status()).problem, null);
});

test('identify again during the retry after a 409 does not make one more visitor', async () => {
  const w = world(), replies = [409, 503, 409];
  w.server.answer = a => a.path === '/v1/identify' ? { status: replies[w.server.of('/v1/identify').length - 1] ?? 409 } : undefined;
  w.dwell.setConsent(true); await settle();
  w.dwell.identify(token('7')); await settle();
  w.dwell.identify(token('7')); await w.clock.go(MINUTE);
  const sent = w.server.of('/v1/identify');
  assert.equal(new Set(sent.map(s => s.body.visitor)).size, 2);
  assert.equal((await w.dwell.status()).messages, 0);
});

test('an expired link sent before any page spoke does not block the page’s fresh token', async () => {
  const w = world();
  w.server.answer = a => a.path === '/v1/identify' ? { status: 503 } : undefined;
  w.dwell.setConsent(true); await settle();
  w.dwell.identify(token('7')); await settle();
  await w.dwell.close();
  w.server.answer = a => a.path === '/v1/identify' ? { status: 403, body: "{\"error\":\"expired\"}" } : undefined;
  const next = w.again();
  await w.clock.go(MINUTE);
  w.server.answer = undefined;
  const links = w.server.of('/v1/identify').length;
  await (next as unknown as { loginSays(who: string): Promise<void> }).loginSays(token('7'));
  await w.clock.go(MINUTE);
  assert.equal(w.server.of('/v1/identify').length, links + 1);
  assert.equal((await next.status()).messages, 0);
});

test('Firebase: waits until it knows, asks for a fresh token, and follows a change', async () => {
  let ready = false, changed = () => {};
  const asked: (boolean | undefined)[] = [];
  const auth = {
    currentUser: null as { getIdToken(fresh?: boolean): Promise<string> } | null,
    authStateReady: async () => { ready = true; },
    onIdTokenChanged: (next: () => void) => { changed = next; },
  };
  const w = world({ login: firebaseLogin(auth) });
  w.dwell.setConsent(true); await w.clock.go(0);
  assert.ok(ready);
  assert.equal(w.server.of('/v1/identify').length, 0);
  auth.currentUser = { getIdToken: async fresh => { asked.push(fresh); return token('7'); } };
  changed(); await w.clock.go(0);
  assert.deepEqual(asked, [false]);
  assert.equal(w.server.of('/v1/identify').length, 1);
});

test('a page behind the bridge follows its own login', async () => {
  const w = world();
  let who: string | null = null, changed = () => {};
  const page = await connectDwell((method, args) => w.dwell.call(method, args), { token: () => who, onChange: f => { changed = f; } });
  page.setConsent(true); await w.clock.go(0);
  who = token('7'); changed(); await w.clock.go(0);
  assert.equal(w.server.of('/v1/identify').length, 1);
  const first = w.store.get('visitor');
  who = null; changed(); await w.clock.go(0);
  assert.notEqual(w.store.get('visitor'), first);
  await page.close();
});

test('a saved token does not count as the fresh one', async () => {
  const w = world();
  w.server.answer = a => a.path === '/v1/identify' ? { status: 503 } : undefined;
  w.dwell.setConsent(true); await settle();
  w.dwell.identify(token('7')); await settle();
  await w.dwell.close();
  const old = token('7'), renewed = `${old}new`;
  w.server.answer = a => a.path === '/v1/identify' && a.body.token === old ? { status: 403, body: '{"error":"expired"}' } : undefined;
  await w.clock.go(HOUR);
  const answers: [boolean, (who: string) => void][] = [];
  const next = w.again({ login: { token: fresh => new Promise<string>(done => { answers.push([fresh, done]); }) } });
  await next.flush(); await settle();
  answers[0]![1](old); await settle();
  assert.equal(answers.at(-1)![0], true, 'asked for a fresh one');
  answers.at(-1)![1](renewed); await w.clock.go(0);
  assert.equal(w.server.of('/v1/identify').at(-1)!.body.token, renewed);
  assert.equal((await next.status()).messages, 0);
});
