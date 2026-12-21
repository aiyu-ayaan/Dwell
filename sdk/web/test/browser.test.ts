// IndexedDB, Web Locks and blocked storage in a real Chrome without a window. Skipped where there is none; CHROME names another one.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { type AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { files, listen } from '../example/files.ts';

const chrome = [process.env.CHROME, 'google-chrome', 'chromium', 'chromium-browser'].find(name => name && spawnSync(name, ['--version']).status === 0);

test('the browser store, four tabs with one sender, and blocked storage', { skip: !chrome && 'no Chrome' }, async () => {
  const events: { key: string; id: string; name: string; session: string; visitor: string }[] = [], folder = mkdtempSync(join(tmpdir(), 'dwell-chrome-'));
  let result!: (r: any) => void, sending = 0, most = 0; // any: what the page found
  const results = new Promise<any>((done, late) => { result = done; setTimeout(() => late(new Error('the page did not finish')), 20_000).unref(); }); // any: as above
  const server = await listen(0, async (request, response) => {
    if (request.method === 'GET') return files(request, response);
    let text = ''; for await (const part of request) text += part;
    const body = JSON.parse(text);
    if (request.url === '/result') { response.end(); return result(body); }
    if (request.url !== '/v1/batch') return void response.end('{"values":{}}');
    most = Math.max(most, ++sending);
    for (const e of body.events) events.push({ key: String(request.headers['x-app-key']), id: e.event_id, name: e.name, session: e.session, visitor: e.visitor });
    await new Promise(done => setTimeout(done, 30));
    sending--;
    response.setHeader('content-type', 'application/json').end(JSON.stringify({ batch: body.batch, accepted: body.events.length, refused: [] }));
  });
  const browser = spawn(chrome!, ['--headless=new', '--no-first-run', '--no-sandbox', '--disable-gpu', `--user-data-dir=${folder}`, `http://127.0.0.1:${(server.address() as AddressInfo).port}/test/browser/`], { stdio: 'ignore' });
  try {
    const r = await results, none = { full: 0, refused: 0, invalid: 0 }, last = (from: number) => Array.from({ length: 12 - from }, (_, i) => `e${i + from}`);
    assert.equal(r.error, undefined);
    assert.deepEqual(r.counts, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10]);
    assert.deepEqual(r.full, [last(2), { events: 10, lost: { ...none, full: 1 } }], 'a lost report is not counted');
    assert.deepEqual(r.few, [2, 3, 3]);
    assert.deepEqual(r.removed, [[...last(3).filter(id => id !== 'e5' && id !== 'e6'), 'report'], { events: 8, lost: { full: 1, refused: 2, invalid: 3 } }]);
    assert.deepEqual(r.other, [r.removed[0], 2], 'another tab sees the same');
    assert.deepEqual(r.forgot, [{ events: 0, lost: none }, ['f'], 0]);
    assert.deepEqual(r.broken, [false, ['kept', 'later'], 1]);

    const tabs = events.filter(e => e.key === 'app_tab');
    assert.equal(tabs.filter(e => e.name === 'step').length, 120);
    assert.equal(new Set(tabs.map(e => e.id)).size, tabs.length, 'nothing was sent twice');
    assert.equal(most, 1, 'one request at a time over all tabs');
    assert.deepEqual(r.left, { events: 0, lost: none });
    assert.equal(new Set(tabs.map(e => e.visitor)).size, 1);

    assert.deepEqual(events.filter(e => e.key === 'app_blocked').map(e => e.name), ['app_opened', 'from_memory']);
    assert.deepEqual([r.blocked.saved, r.blocked.waiting, r.blocked.consent], [false, 0, true]);
  } finally {
    browser.kill(); await new Promise(done => browser.once('exit', done));
    server.closeAllConnections(); server.close();
    rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
  }
});
