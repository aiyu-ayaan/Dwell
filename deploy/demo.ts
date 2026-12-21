// Fills an app with made-up people, so the admin app has something to show. Only for a local installation.
//   NODE_EXTRA_CA_CERTS=deploy/certs/cert.pem node deploy/demo.ts app_...
// Everything goes through the same endpoints as from a real app. The app needs web, desktop and android.
import { randomUUID } from 'node:crypto';

const key = process.argv[2], url = process.argv[3] ?? 'https://localhost:8443';
if (!key?.startsWith('app_')) throw new Error('Give the key of an app');
if (!['localhost', '127.0.0.1'].includes(new URL(url).hostname)) throw new Error('Made-up numbers belong only on a local installation');

const DAY = 86_400_000, ACTIONS = ['open', 'document_created', 'document_exported', 'search', 'settings_changed'];
const VERSIONS = { web: ['5.2.0', '5.1.0'], desktop: ['2.4.1', '2.4.0', '2.3.0'], android: ['3.1.0', '3.0.2'] };
const TEXTS: [string, number | null, string][] = [
  ['problem', null, 'The export stops at page 12 when a page has a wide table.'], ['idea', null, 'Please let me sort folders by the date I last opened them.'],
  ['rating', 5, 'Fast, and it works without internet.'], ['rating', 2, 'The new menu hides the search.'], ['other', null, 'Which formats can I import?'],
];
const pick = <T>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)];

/** `names` is the ID that the answer has to repeat. Without it nothing was saved, also when the answer is 200. */
async function send(path: string, body: unknown, names: string): Promise<void> {
  for (let attempt = 0; attempt < 10; attempt++) {
    const r = await fetch(url + path, { method: 'POST', redirect: 'error', headers: { 'x-app-key': key, 'content-type': 'application/json' }, body: JSON.stringify(body) });
    if (r.ok) { if ((await r.text()).includes(names)) return; throw new Error(`${path} answered without a receipt`); }
    if (r.status !== 429 && r.status !== 503) throw new Error(`${path} answered ${r.status}: ${await r.text()}`);
    await new Promise(done => setTimeout(done, 1000 * Number(r.headers.get('retry-after') ?? 1)));
  }
  throw new Error(`${path} was refused 10 times`);
}

let events = 0;
for (let person = 0; person < 150; person++) {
  const platform = pick(['web', 'web', 'desktop', 'android'] as const), install = randomUUID(), visitor = randomUUID(), now = Date.now();
  const first = Math.floor(Math.random() ** 1.5 * 60), list = [];
  for (let ago = first; ago >= 0; ago--) {
    if (ago !== first && Math.random() > 0.3) continue;
    const session = randomUUID(), start = now - ago * DAY - Math.random() * (ago ? DAY / 2 : 240_000);
    for (let i = 0; i <= Math.random() * 6; i++) list.push({ event_id: randomUUID(), ts: Math.round(Math.min(now, start + i * 20_000)), visitor, session, name: i ? pick(ACTIONS) : 'open', version: VERSIONS[platform][ago > 14 ? VERSIONS[platform].length - 1 : 0] });
  }
  const batch = randomUUID();
  await send('/v1/batch', { batch, sent_at: now, install, platform, events: list }, batch);
  events += list.length;
}
for (const [kind, score, message] of TEXTS) {
  const platform = pick(['web', 'desktop', 'android'] as const), id = randomUUID();
  await send('/v1/feedback', { id, install: randomUUID(), platform, version: VERSIONS[platform][0], kind, score, message }, id);
}
console.log(`Sent ${events} events of 150 people and ${TEXTS.length} pieces of feedback`);
