// Fills apps with made-up people, so the admin app has something to show. Only for a local installation. "pnpm demo" makes the apps and runs it.
//   NODE_EXTRA_CA_CERTS=deploy/certs/cert.pem node deploy/demo.ts https://localhost:8443 fieldnote=app_...=<sign-in key> scan=...
// Everything goes through the same endpoints as from a real app.
import { createHmac, randomUUID } from 'node:crypto';
import { setTimeout as wait } from 'node:timers/promises';

type Platform = 'web' | 'desktop' | 'android';
type Demo = { people: number; platforms: [Platform, number][]; versions: Partial<Record<Platform, string[]>>; actions: [string, number][]; minutes: number; texts: [string, number | null, string][] };

const DAY = 86_400_000;
const DEMOS: Record<string, Demo> = {
  fieldnote: { people: 320, platforms: [['web', .5], ['desktop', .3], ['android', .35]], minutes: 14,
    versions: { web: ['5.2.0', '5.1.0'], desktop: ['2.8.1', '2.7.4', '2.6.0'], android: ['2.3.7', '2.3.5'] },
    actions: [['note_created', .8], ['note_searched', .5], ['document_exported', .3], ['link_shared', .25], ['photo_added', .3], ['settings_opened', .12]],
    texts: [['problem', null, 'The export stops at page 12 when a page has a wide table.'], ['idea', null, 'Please let me sort folders by the date I last opened them.'], ['rating', 5, 'Fast, and it works without internet.'], ['rating', 2, 'The new menu hides the search.'], ['other', null, 'Which formats can I import?']] },
  scan: { people: 180, platforms: [['android', 1]], minutes: 4, versions: { android: ['1.9.0', '1.8.2', '1.7.0'] },
    actions: [['page_scanned', .9], ['text_recognised', .45], ['scan_shared', .35], ['scan_deleted', .1]],
    texts: [['problem', null, 'Receipts with a dark background come out black.'], ['rating', 4, 'Does what it should.'], ['idea', null, 'Several pages in one go would save me a lot of time.']] },
  boards: { people: 120, platforms: [['web', .75], ['desktop', .4]], minutes: 22, versions: { web: ['3.4.0'], desktop: ['1.2.0', '1.1.3'] },
    actions: [['card_moved', .85], ['card_created', .6], ['board_shared', .2], ['filter_used', .3]],
    texts: [['idea', null, 'A calendar view of the cards, please.'], ['problem', null, 'Moving a card with the keyboard skips a column.']] },
};
// Custom fields: what these actions send along.
const DETAILS: Record<string, () => Record<string, unknown>> = {
  document_exported: () => ({ format: pick(['pdf', 'pdf', 'pdf', 'docx', 'markdown']), pages: 1 + Math.floor(Math.random() ** 3 * 60), with_photos: Math.random() < .3 }),
  note_searched: () => ({ results: Math.floor(Math.random() ** 2 * 40) }), link_shared: () => ({ shared_to: pick(['email', 'message', 'copied link']) }),
  page_scanned: () => ({ pages: 1 + random(6), quality: pick(['good', 'good', 'dark', 'blurred']) }), board_shared: () => ({ people_invited: 1 + random(8) }), card_moved: () => ({ to_column: pick(['Doing', 'Done', 'Done', 'Waiting']) }),
};
// Address ranges of universities, only to be looked up on this computer. Nothing is sent to them. The number is how often one is used.
const PLACES: [string, number][] = [['129.187', 14], ['134.100', 9], ['130.149', 8], ['14.139', 16], ['128.32', 10], ['128.100', 6], ['131.111', 9], ['130.161', 6], ['147.83', 4], ['133.11', 5], ['143.107', 4], ['149.156', 3], ['128.250', 2]];

const [url, ...given] = process.argv.slice(2), apps = given.map(g => g.split('='));
if (!apps.length || !apps.every(([id, key, secret]) => DEMOS[id] && key?.startsWith('app_') && secret)) throw new Error('Give the address, then for example fieldnote=app_...=<sign-in key>');
if (!['localhost', '127.0.0.1'].includes(new URL(url).hostname)) throw new Error('Made-up numbers belong only on a local installation');

const random = (max: number) => Math.floor(Math.random() * max), pick = <T>(list: readonly T[]): T => list[random(list.length)];
function address(): string {
  let at = Math.random() * PLACES.reduce((n, [, w]) => n + w, 0);
  return `${PLACES.find(([, w]) => (at -= w) < 0)![0]}.${random(250)}.${1 + random(250)}`;
}
/** `names` is the ID that the answer has to repeat. Without it nothing was saved, also when the answer is 200. */
async function send(key: string, path: string, from: string, body: unknown, names: string): Promise<void> {
  for (let attempt = 0; attempt < 30; attempt++) {
    const r = await fetch(url + path, { method: 'POST', redirect: 'error', headers: { 'x-app-key': key, 'x-forwarded-for': from, 'content-type': 'application/json' }, body: JSON.stringify(body) });
    if (r.ok) { if ((await r.text()).includes(names)) return; throw new Error(`${path} answered without a receipt`); }
    // A new key works after about 10 seconds.
    if (![401, 429, 503].includes(r.status)) throw new Error(`${path} answered ${r.status}: ${await r.text()}`);
    await wait(1000 * Number(r.headers.get('retry-after') ?? 1));
  }
  throw new Error(`${path} was refused 30 times`);
}

/** What the company's own backend does after somebody signs in. */
function token(user: string, secret: string): string {
  const part = (o: unknown) => Buffer.from(JSON.stringify(o)).toString('base64url'), signed = `${part({ alg: 'HS256', typ: 'JWT' })}.${part({ sub: user, exp: Math.floor(Date.now() / 1000) + 3600 })}`;
  return `${signed}.${createHmac('sha256', secret).update(signed).digest('base64url')}`;
}

/** Days before today with a visit: many leave soon, some stay for good. */
function visits(first: number): number[] {
  const loyal = Math.random() ** 1.6, days = [first];
  for (let ago = first - 1; ago >= 0; ago--) {
    const weekend = [0, 6].includes(new Date(Date.now() - ago * DAY).getDay()) ? .5 : 1;
    if (Math.random() < weekend * (loyal * .55 + .35 * Math.exp(-(first - ago) / 4))) days.push(ago);
  }
  return days;
}

let events = 0, visitors = 0;
const jobs: (() => Promise<void>)[] = [], now = Date.now();
for (const [id, key, secret] of apps) {
  const demo = DEMOS[id];
  for (let i = 0; i < demo.people; i++) {
    const user = Math.random() < .6 ? `user-${1000 + i}` : undefined, from = address();
    const on = demo.platforms.filter(([, share]) => Math.random() < share).map(([p]) => p);
    const start = random(75);
    for (const [n, platform] of (on.length ? on : [demo.platforms[0][0]]).entries()) {
      const install = randomUUID(), visitor = randomUUID(), versions = demo.versions[platform]!, slow = random(12), list = [];
      for (const ago of visits(Math.max(0, start - n * random(12)))) {
        const session = randomUUID(), version = versions[Math.min(versions.length - 1, Math.floor((ago + slow) / 24))];
        // Today's visits are in the last hours, a few of them just now.
        let ts = ago ? now - ago * DAY - random(DAY / 3) : now - random(Math.random() < .3 ? 240_000 : DAY / 6);
        const until = Math.min(now, ts + demo.minutes * 60_000 * (.15 + Math.random() ** 2 * 3));
        list.push({ event_id: randomUUID(), ts, visitor, session, name: 'app_opened', version });
        while ((ts += 15_000 + random(150_000)) < until) { const [name, often] = pick(demo.actions); if (Math.random() < often) list.push({ event_id: randomUUID(), ts, visitor, session, name, version, props: DETAILS[name]?.() }); }
      }
      events += list.length; visitors++;
      if (user) jobs.push(() => send(key, '/v1/identify', from, { install, visitor, platform, token: token(user, secret) }, visitor));
      for (let at = 0; at < list.length; at += 900) { const batch = randomUUID(); jobs.push(() => send(key, '/v1/batch', from, { batch, sent_at: now, install, platform, events: list.slice(at, at + 900) }, batch)); }
    }
  }
  for (const [kind, score, message] of demo.texts) {
    const platform = pick(demo.platforms)[0], note = randomUUID();
    jobs.push(() => send(key, '/v1/feedback', address(), { id: note, install: randomUUID(), platform, version: demo.versions[platform]![0], kind, score, message }, note));
  }
}
await Promise.all(Array.from({ length: 6 }, async () => { for (let job = jobs.pop(); job; job = jobs.pop()) await job(); }));
console.log(`Sent ${events} events from ${visitors} browsers and installed apps to ${apps.length} apps. They appear within seconds.`);
