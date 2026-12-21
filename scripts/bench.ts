// How long reports take with many events. "pnpm bench" makes 10 million, "pnpm bench 1" makes 1 million.
// It uses the databases for tests (docker-compose.local.db.yml), asks a real admin service what the pages ask, and removes everything it made.
import { spawn, spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { cpus, totalmem } from 'node:os';

const MILLIONS = Number(process.argv[2] ?? 10), RUNS = 5, AT_ONCE = 5, server = process.env.DWELL_SERVER, SITE = 'http://127.0.0.1:18095';
if (!Number.isInteger(MILLIONS) || MILLIONS < 1 || MILLIONS > 100) throw new Error('Use: pnpm bench <millions of events, 1 to 100>');
if (!server) throw new Error('Start it with "pnpm bench"');
const env = { ...process.env, LISTEN: '127.0.0.1:18095', DWELL_PUBLIC_URL: SITE, DWELL_SECRET_KEY: Buffer.alloc(32, 'only for a benchmark').toString('base64') };

function dwell(...args: string[]): string {
  const r = spawnSync(server!, args, { env, encoding: 'utf8' });
  if (r.status !== 0) throw new Error(r.stderr);
  return r.stdout.trim();
}
async function clickhouse(sql: string): Promise<string> {
  const r = await fetch('http://127.0.0.1:18123/?database=dwell', { method: 'POST', body: sql, headers: { 'X-ClickHouse-User': 'dwell', 'X-ClickHouse-Key': 'dwell-dev' } }), text = await r.text();
  if (!r.ok) throw new Error(text);
  return text.trim();
}

/** Visits of 10 events about 40 seconds apart, in the last 60 days. 20,000 people for each million, on up to three devices. Half of them sign in. */
async function fill(app: number, millions: number) {
  const visitor = "reinterpretAsUUID(concat(leftPad(toString(p), 8, '0'), 'visi', leftPad(pl, 4, 'x')))";
  for (let m = 0; m < millions; m++) await clickhouse(`INSERT INTO events SELECT ${app}, ['app_opened', 'note_created', 'note_searched', 'document_exported', 'photo_added', 'link_shared', 'settings_opened'][1 + cityHash64(number) % 7],
    fromUnixTimestamp64Milli(toInt64((toUnixTimestamp(now()) - 600 - cityHash64(s, 1) % 5184000) * 1000 + e * 40000 + cityHash64(number, 2) % 30000)) AS t, t, toDate(t, 'UTC'), generateUUIDv4(),
    ${visitor}, ${visitor}, reinterpretAsUUID(leftPad(toString(s), 16, 's')), pl, ['5.2.0', '5.1.0', '5.0.1'][1 + p % 3], ['IN', 'DE', 'US', 'GB'][1 + p % 4], '', '', if(cityHash64(number) % 7 = 3, '{"format":"pdf","pages":4}', '{}')
    FROM (SELECT number, intDiv(number, 10) AS s, number % 10 AS e, cityHash64(s, 9) % ${millions * 20_000} AS p, ['web', 'desktop', 'android'][1 + cityHash64(s, 3) % 3] AS pl FROM numbers(${m * 1_000_000}, 1000000))`);
  await clickhouse(`INSERT INTO links SELECT ${app}, visitor, reinterpretAsUUID(concat(substring(reinterpretAsFixedString(visitor), 1, 8), 'personid')) FROM (SELECT DISTINCT visitor FROM events WHERE app = ${app}) WHERE cityHash64(substring(reinterpretAsFixedString(visitor), 1, 8)) % 2 = 0`);
}

/** What the writer does: one insert each second, here with 1,000 events of 100 people who are there now. */
async function arrive(app: number, second: number) {
  await clickhouse(`INSERT INTO events SELECT ${app}, 'app_opened', now64(3) AS t, t, toDate(t, 'UTC'), generateUUIDv4(), reinterpretAsUUID(leftPad(toString(number % 100), 16, 'n')) AS v, v, reinterpretAsUUID(leftPad(toString(number % 100 + ${second} * 100), 16, 'l')), 'web', '5.2.0', 'IN', '', '', '{}' FROM numbers(1000)`);
}

const [app, small, smaller] = ['', ' small', ' smaller'].map(name => Number(dwell('create-app', `Benchmark ${Date.now()}${name}`, 'web,desktop,android', 'UTC').match(/app (\d+)/)![1])), OTHERS = Math.max(1, Math.round(MILLIONS / 5));
const member = `bench-${Date.now()}@dwell.example`;
const service = spawn(server, ['admin'], { env, stdio: 'inherit' });
try {
  for (let i = 0; ; i++) { if (await fetch(`${SITE}/api/me`).then(() => true, () => false)) break; if (i > 50) throw new Error('The admin service did not start'); await new Promise(r => setTimeout(r, 100)); }
  const token = dwell('invite-owner', member).split('#')[1], json = { 'content-type': 'application/json', origin: SITE };
  const joined = await fetch(`${SITE}/api/invites/accept`, { method: 'POST', headers: json, body: JSON.stringify({ token, name: 'Benchmark', password: randomUUID() }) });
  if (!joined.ok) throw new Error(await joined.text());
  const cookie = joined.headers.getSetCookie().map(c => c.split(';')[0]).join('; ');
  const ask = async (path: string): Promise<unknown> => { const r = await fetch(`${SITE}/api${path}`, { headers: { cookie } }); if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`); return r.json(); };
  const timed = async (work: () => Promise<unknown>) => { const start = performance.now(); await work(); return (performance.now() - start) / 1000; };

  console.error(`Making ${MILLIONS + 2 * OTHERS} million events ...`);
  const made = await timed(async () => { await fill(app, MILLIONS); await fill(small, OTHERS); await fill(smaller, OTHERS); });
  // Nobody gets this many events at once. The time it takes to put them in order is not part of a report.
  while (await clickhouse("SELECT count() FROM system.merges WHERE database = 'dwell'") !== '0') await new Promise(r => setTimeout(r, 500));
  // A fast answer is worth nothing when it is wrong: all events must be in the report.
  const usage = await ask(`/reports/usage?app=${app}&days=90`) as { people: number; actions: { times: number }[] }, counted = usage.actions.reduce((n, a) => n + a.times, 0);
  if (counted !== MILLIONS * 1_000_000) throw new Error(`The report counts ${counted} events`);

  const of = `app=${app}&days=30`, event = `${of}&name=document_exported`, steps = encodeURIComponent('["app_opened","note_created","note_searched"]');
  const dashboard = [`/reports?${of}`, `/reports/usage?${of}`, `/apps/${app}/fields`, `/reports/funnel?${of}&hours=168&steps=${steps}`];
  const all = () => Promise.all(dashboard.map(ask));
  const views = ['days=30', 'days=7', 'days=30&platform=web', 'days=30&platform=desktop', 'days=30&platform=android'].map(v => dashboard.map(path => path.replace('days=30', v)));
  const PAGES: [string, () => Promise<unknown>][] = [
    ['Dashboard of an app, everything on it', all], ['People, visits and time, day by day', () => ask(dashboard[0])], ['What people do, who comes back, versions', () => ask(dashboard[1])], ['Where people stop', () => ask(dashboard[3])],
    ['One event, day by day', () => ask(`/reports/event?${event}`)], ['One event, split by a custom field', () => ask(`/reports/event?${event}&by=format`)], ['Values of a custom field', () => ask(`/reports/field?${of}&key=format`)],
    ['Devices', () => ask(`/reports/devices?${of}`)], ['Places', () => ask(`/reports/places?${of}`)], ['List of people', () => ask(`/people?${of}`)],
    [`Dashboard, ${AT_ONCE} people at once`, () => Promise.all(Array.from({ length: AT_ONCE }, all))], [`Dashboard, ${views.length} people at once with different filters`, () => Promise.all(views.flat().map(ask))],
    ['All apps together', () => Promise.all(['/reports?days=30', '/reports/usage?days=30'].map(ask))]];
  console.log(`${MILLIONS} million events in the app, ${OTHERS} million in each of two more, ${usage.people.toLocaleString('en')} people, 60 days. ${cpus()[0].model}, ${cpus().length} threads, ${Math.round(totalmem() / 2 ** 30)} GB of memory, ClickHouse limited to 4 GB. Making the events took ${made.toFixed(0)} seconds.\n\n| Report, last 30 days | Typical | Slowest of ${RUNS} | Again at once |\n| --- | --- | --- | --- |`);
  const measure = async (name: string, work: () => Promise<unknown>) => {
    const t: number[] = [];
    for (let i = 0; i < RUNS; i++) { await clickhouse('SYSTEM DROP QUERY CACHE'); t.push(await timed(work)); } // every run counts from the start
    const again = await timed(work);
    t.sort((a, b) => a - b);
    console.log(`| ${name} | ${t[RUNS >> 1].toFixed(2)} s | ${t[RUNS - 1].toFixed(2)} s | ${again.toFixed(2)} s |`);
  };
  for (const [name, work] of PAGES) await measure(name, work);
  let open = true, second = 0;
  const arriving = (async () => { while (open) { const next = new Promise(r => setTimeout(r, 1000)); await arrive(app, second++); await next; } })();
  await measure('Dashboard, while 1,000 events arrive each second', all);
  open = false; await arriving;
  const later = await ask(`/reports/usage?app=${app}&days=90`) as { actions: { times: number }[] }, more = later.actions.reduce((n, a) => n + a.times, 0) - counted;
  if (more !== second * 1000) throw new Error(`${second * 1000} events arrived and the report counts ${more}`);
} finally {
  service.kill();
  // Only what this run made.
  for (const table of ['events', 'activity', 'visits', 'links']) await clickhouse(`DELETE FROM ${table} WHERE app IN (${app}, ${small}, ${smaller})`);
  spawnSync('docker', ['compose', '-f', 'docker-compose.local.db.yml', 'exec', '-T', 'postgres', 'psql', '-qU', 'dwell', '-d', 'dwell', '-c', `DELETE FROM team_member WHERE email = '${member}'`, '-c', `DELETE FROM app WHERE id IN (${app}, ${small}, ${smaller})`], { stdio: 'inherit' });
}
