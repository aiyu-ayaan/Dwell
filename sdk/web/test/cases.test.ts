// The cases that every library runs, through the whole client: a call goes in, a request comes out, and the answer shows in what is kept.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { type FakeServer, type World, SECOND, settle, test, token, world } from './fake.ts';

interface AnswerCase { case: string; status: number; headers?: Record<string, string>; body: string; do: string; seconds?: number; dropped?: number; values?: unknown; etag?: string }
const cases = JSON.parse(readFileSync(new URL('../../../contract/cases.json', import.meta.url), 'utf8')) as {
  batch_answers: AnswerCase[]; identify_answers: AnswerCase[]; feedback_answers: AnswerCase[]; config_answers: AnswerCase[];
  config_reads: { values: Record<string, unknown>; reads: { key: string; as: string; default: any; gives: unknown }[] }; // any: each kind of read has its own type
  events: { case: string; name?: string; name_repeat?: [string, number]; props?: Record<string, unknown>; prop_repeat?: [string, number]; prop_nested?: number; good: boolean }[];
  feedback: { case: string; kind: any; score: number | null; message?: string; message_repeat?: [string, number]; good: boolean }[]; // any: also kinds that do not exist
  waits: { failures: number; from: number; to: number }[];
};

/** Answers the first request to this path with the case, and the later ones like Dwell. */
function once(server: FakeServer, path: string, c: AnswerCase) {
  let done = false;
  server.answer = a => {
    if (done || a.path !== path) return;
    done = true;
    if (c.status === 0) throw new TypeError('no network');
    const body = c.body.replace('$batch', a.body.batch).replace('$event', a.body.events?.[0].event_id).replace('$visitor', a.body.visitor).replace('$id', a.body.id);
    return { status: c.status, headers: c.headers, body };
  };
}

/** The next request comes exactly at this many seconds, with the random part at its smallest. */
async function nextAfter({ clock, server }: World, path: string, seconds: number) {
  const n = server.of(path).length;
  await clock.go(seconds * SECOND - 1);
  assert.equal(server.of(path).length, n, 'too early');
  await clock.go(1);
  assert.equal(server.of(path).length, n + 1, 'the next try is missing');
}

for (const c of cases.batch_answers) test(`batch: ${c.case}`, async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  w.dwell.setInUse(true); w.dwell.track('one'); // with app_opened these are two events
  await settle();
  once(w.server, '/v1/batch', c);
  await w.dwell.flush(); await settle();
  const sent = w.server.of('/v1/batch'), { waiting, dropped } = await w.dwell.status();
  assert.equal(sent[0]!.body.events.length, 2);
  if (c.do === 'delete') {
    assert.equal(waiting, 0);
    const reports = sent.slice(1).flatMap(s => s.body.events);
    assert.deepEqual(reports.map(e => [e.name, e.props]), c.dropped ? [['events_dropped', { full: 0, refused: c.dropped, invalid: 0 }]] : []);
    assert.deepEqual(dropped, { full: 0, refused: 0, invalid: 0 });
  } else if (c.do === 'split') {
    assert.deepEqual(sent.map(s => s.body.events.length), [2, 1, 1]);
    assert.equal(waiting, 0);
  } else {
    assert.equal(sent.length, 1); assert.equal(waiting, 2);
    await nextAfter(w, '/v1/batch', c.do === 'wait' ? c.seconds! : 5);
    assert.deepEqual(w.server.of('/v1/batch')[1]!.body.events.slice(0, 2), sent[0]!.body.events, 'a retry changes nothing in the events');
  }
});

for (const c of cases.identify_answers) test(`identify: ${c.case}`, async () => {
  const w = world();
  w.dwell.setConsent(true); await settle();
  once(w.server, '/v1/identify', c);
  w.dwell.identify(token('7'));
  await settle();
  const sent = w.server.of('/v1/identify'), { messages } = await w.dwell.status();
  if (c.do === 'delete' || c.do === 'drop' || c.do === 'fresh') { // without a login to ask, too old is refused
    assert.equal(sent.length, 1); assert.equal(messages, 0);
    w.dwell.identify(token('7')); await settle();
    assert.equal(w.server.of('/v1/identify').length, c.do === 'delete' ? 1 : 2, 'linked once, or free to try again');
  } else if (c.do === 'new_visitor') {
    assert.equal(sent.length, 2); assert.equal(messages, 0);
    assert.notEqual(sent[0]!.body.visitor, sent[1]!.body.visitor);
  } else {
    assert.equal(sent.length, 1); assert.equal(messages, 1);
    await nextAfter(w, '/v1/identify', c.do === 'wait' ? c.seconds! : 5);
  }
});

for (const c of cases.feedback_answers) test(`feedback answer: ${c.case}`, async () => {
  const w = world();
  once(w.server, '/v1/feedback', c);
  assert.ok(w.dwell.feedback('problem', null, 'It crashed'));
  await settle();
  const { messages } = await w.dwell.status();
  assert.equal(w.server.of('/v1/feedback').length, 1);
  if (c.do === 'delete' || c.do === 'drop') assert.equal(messages, 0);
  else {
    assert.equal(messages, 1);
    await nextAfter(w, '/v1/feedback', c.do === 'wait' ? c.seconds! : 5);
    assert.equal(w.server.of('/v1/feedback')[1]!.body.id, w.server.of('/v1/feedback')[0]!.body.id);
  }
});

for (const c of cases.config_answers) test(`config: ${c.case}`, async () => {
  const w = world(), old = { values: { a: 1 }, etag: '"old"', at: 1 };
  await w.dwell.close();
  w.store.set('config', JSON.stringify(old));
  once(w.server, '/v1/config', c);
  w.server.asked = [];
  const dwell = w.again();
  await w.clock.go(0);
  assert.equal(w.server.of('/v1/config')[0]!.headers.get('if-none-match'), '"old"');
  const saved = JSON.parse(w.store.get('config')!);
  if (c.do === 'save') assert.deepEqual([saved.values, saved.etag], [c.values, c.etag]);
  else assert.deepEqual([saved.values, saved.etag], [old.values, old.etag]);
  assert.deepEqual(dwell.config.all(), { a: 1 }, 'new values wait for the next start');
  if (c.do === 'save' || c.do === 'keep') return;
  assert.ok(dwell.config.info().problem);
  await nextAfter(w, '/v1/config', Math.max(10, c.seconds ?? 0)); // never twice in 10 seconds
});

test('config: reads', () => {
  const w = world();
  w.store.set('config', JSON.stringify({ values: cases.config_reads.values, etag: null, at: 0 }));
  const { config } = w.again();
  for (const r of cases.config_reads.reads) {
    const read = { bool: config.bool, text: config.text, number: config.number, whole_number: config.wholeNumber, json: config.json }[r.as]!.bind(config);
    assert.deepEqual(read(r.key, r.default), r.gives, `${r.key} as ${r.as}`);
  }
});

/** This many groups inside each other, the outermost included. */
const nested = (levels: number) => { let value: unknown = 1; for (let i = 0; i < levels; i++) value = { p: value }; return value as Record<string, unknown>; };
const full = (text: string | undefined, repeat: [string, number] | undefined) => repeat ? repeat[0].repeat(repeat[1]) : text!;

const own: typeof cases.events = [
  { case: '20 levels', name: 'x', prop_nested: 20, good: true }, { case: '21 levels', name: 'x', prop_nested: 21, good: false }, { case: 'so deep that recursion would fail', name: 'x', prop_nested: 200_000, good: false },
  { case: 'brackets in a text are no levels', name: 'x', props: { a: '{[\\"'.repeat(50) }, good: true }, { case: 'lists are levels', name: 'x', props: { a: JSON.parse('['.repeat(20) + ']'.repeat(20)) }, good: false },
];
test('events: what is kept', async () => {
  for (const c of [...cases.events, ...own]) {
    const { dwell, store } = world({ url: 'https://dwell.example' }, {});
    dwell.setConsent(true); await settle();
    dwell.track(full(c.name, c.name_repeat), c.prop_nested ? nested(c.prop_nested) : c.prop_repeat ? { k: full('', c.prop_repeat) } : c.props);
    const { waiting, dropped } = await dwell.status();
    assert.deepEqual([waiting, dropped.invalid], c.good ? [2, 0] : [0, 1], c.case);
    if (c.good && c.props) assert.deepEqual(JSON.parse(store.recent(1e6)[1]!.text).props, c.props);
  }
});

test('feedback: what is valid', () => {
  for (const c of cases.feedback) assert.equal(world().dwell.feedback(c.kind, c.score, full(c.message, c.message_repeat)), c.good, c.case);
});

test('waits: from the shortest to the longest', async () => {
  for (const c of cases.waits) for (const [random, seconds] of [[0, c.from], [1, c.to]] as const) {
    const w = world({}, { random: () => random });
    w.dwell.setConsent(true); await settle();
    w.server.down = true;
    w.store.set('wait', JSON.stringify({ from: w.clock.now(), until: 0, failures: c.failures - 1, asked: false, why: '' }));
    w.dwell.track('one');
    await w.dwell.flush(); await settle();
    await nextAfter(w, '/v1/batch', seconds);
  }
});

test('a wait that the server asked for is at most half as long again', async () => {
  const w = world({}, { random: () => 1 });
  w.server.answer = a => a.path === '/v1/batch' ? { status: 503, headers: { 'retry-after': '10' } } : undefined;
  w.dwell.setConsent(true); await settle(); w.dwell.track('one');
  await w.dwell.flush(); await settle();
  await nextAfter(w, '/v1/batch', 15);
});
