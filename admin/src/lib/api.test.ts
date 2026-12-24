import { test } from 'node:test';
import assert from 'node:assert/strict';
import { api, Failed, invalidate, reason, returnError } from './api.ts';

function mockFetch(handler: (url: string, init?: RequestInit) => Promise<Response>) {
  const original = globalThis.fetch;
  globalThis.fetch = ((input: string | URL | Request, init?: RequestInit) =>
    handler(typeof input === 'string' ? input : input instanceof URL ? input.toString() : input.url, init)) as typeof fetch;
  return () => { globalThis.fetch = original; };
}

test('the reason of the server is shown, and an nginx page never is', () => {
  assert.equal(reason(400, '{"error":"The email address or password is wrong"}'), 'The email address or password is wrong.');
  for (const [status, body] of [[429, '<html>429</html>'], [503, ''], [404, '{}'], [500, 'null']] as const) assert.doesNotMatch(reason(status, body), /[<{]/);
});

test('a login service that failed always gives a text, and never one from the address', () => {
  assert.equal(returnError(''), '');
  assert.match(returnError('?error=not-connected'), /invite link/);
  assert.match(returnError('?error=second-factor'), /choose one/);
  assert.doesNotMatch(returnError('?error=<b>call us</b>'), /call us/);
});

test('concurrent identical GET requests are deduplicated into one fetch', async () => {
  invalidate();
  let calls = 0;
  let release!: () => void;
  const gate = new Promise<void>(r => { release = r; });
  const restore = mockFetch(async (url) => {
    calls++;
    assert.equal(url, '/api/reports?days=30');
    await gate;
    return new Response(JSON.stringify({ ok: true }), { status: 200 });
  });
  try {
    const p1 = api<{ ok: boolean }>('GET', '/reports?days=30');
    const p2 = api<{ ok: boolean }>('GET', '/reports?days=30');
    release();
    const [r1, r2] = await Promise.all([p1, p2]);
    assert.equal(calls, 1);
    assert.deepEqual(r1, { ok: true });
    assert.deepEqual(r2, { ok: true });
  } finally {
    restore();
    invalidate();
  }
});

test('GET TTL caching serves /me and /apps from cache until invalidated by mutation or helper', async () => {
  invalidate();
  let calls = 0;
  const restore = mockFetch(async (url, init) => {
    if ((init?.method ?? 'GET') === 'POST') return new Response(null, { status: 204 });
    calls++;
    return new Response(JSON.stringify({ call: calls, url }), { status: 200 });
  });
  try {
    const first = await api<{ call: number }>('GET', '/me');
    const second = await api<{ call: number }>('GET', '/me');
    assert.equal(calls, 1);
    assert.equal(first.call, 1);
    assert.equal(second.call, 1);

    // Explicit mutation invalidates cached GETs.
    await api('POST', '/apps', { name: 'Demo' });
    const third = await api<{ call: number }>('GET', '/me');
    assert.equal(calls, 2);
    assert.equal(third.call, 2);

    // Prefix invalidation clears only matching keys.
    await api('GET', '/apps');
    assert.equal(calls, 3);
    invalidate('/me');
    await api('GET', '/apps');
    assert.equal(calls, 3);
    await api('GET', '/me');
    assert.equal(calls, 4);
  } finally {
    restore();
    invalidate();
  }
});

test('AbortSignal cancels a single waiter without cancelling another shared waiter, and aborts fetch when all waiters abort', async () => {
  invalidate();
  let underlyingAborted = false;
  let release!: () => void;
  const gate = new Promise<void>(r => { release = r; });
  const restore = mockFetch(async (_url, init) => {
    init?.signal?.addEventListener('abort', () => { underlyingAborted = true; });
    await gate;
    return new Response(JSON.stringify({ ok: 1 }), { status: 200 });
  });
  try {
    const c1 = new AbortController();
    const c2 = new AbortController();
    const p1 = api<{ ok: number }>('GET', '/reports?days=7', undefined, { signal: c1.signal });
    const p2 = api<{ ok: number }>('GET', '/reports?days=7', undefined, { signal: c2.signal });

    c1.abort();
    await assert.rejects(p1, (e: unknown) => e instanceof Error && e.name === 'AbortError');
    assert.equal(underlyingAborted, false);

    release();
    assert.deepEqual(await p2, { ok: 1 });
  } finally {
    restore();
    invalidate();
  }

  // Sole caller aborting cancels underlying fetch.
  let soleAborted = false;
  const restore2 = mockFetch(async (_url, init) => new Promise<Response>((_res, rej) => {
    init?.signal?.addEventListener('abort', () => {
      soleAborted = true;
      rej(new DOMException('Aborted', 'AbortError'));
    });
  }));
  try {
    const c = new AbortController();
    const p = api('GET', '/reports?days=90', undefined, { signal: c.signal });
    c.abort();
    await assert.rejects(p, (e: unknown) => e instanceof Error && e.name === 'AbortError');
    assert.equal(soleAborted, true);
  } finally {
    restore2();
    invalidate();
  }
});

test('non-OK responses throw Failed and are never cached', async () => {
  invalidate();
  let calls = 0;
  const restore = mockFetch(async () => {
    calls++;
    if (calls === 1) return new Response(JSON.stringify({ error: 'Not ready' }), { status: 503 });
    return new Response(JSON.stringify({ ok: true }), { status: 200 });
  });
  try {
    await assert.rejects(api('GET', '/me'), (e: unknown) => e instanceof Failed && e.status === 503 && e.message === 'Not ready.');
    const ok = await api<{ ok: boolean }>('GET', '/me');
    assert.equal(calls, 2);
    assert.deepEqual(ok, { ok: true });
  } finally {
    restore();
    invalidate();
  }
});
