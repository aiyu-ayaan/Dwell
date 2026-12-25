// Versions and releases of the parts. Each has its own version and its own tags, so one can be stable while another is in beta.
// The rules for people are in docs/releases.md. The release workflow starts this:
//   node scripts/release.ts check   tests the rules below
//   node scripts/release.ts plan    what is due (in the files, but without a tag) and what the markers since the last tag ask for
//   node scripts/release.ts bump    writes the asked versions and changelogs, and prints the text of the pull request
//   node scripts/release.ts tag <part>     after publishing: the tag and the release on GitHub, with the newest entry of the changelog
import { deepStrictEqual, strictEqual, throws } from 'node:assert';
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

type Version = { major: number; minor: number; patch: number; channel: string; count: number };
/** `files`: every place that holds the version, as [file, pattern with the version as its second group]. The first one is read. */
type Part = { files: [string, RegExp][]; changelog: string; paths: string[] };

const ROOT = join(import.meta.dirname, '..');
const V = String.raw`(\d+\.\d+\.\d+(?:-(?:alpha|beta)\.\d+)?)`;
const lock = (crate: string): [string, RegExp] => ['Cargo.lock', new RegExp(`(name = "${crate}"\nversion = ")${V}`)];
const crate = new RegExp(`(^version = ")${V}`, 'm');

const PARTS: Record<string, Part> = {
  server: { files: [['server/Cargo.toml', crate], lock('dwell-server')], changelog: 'server/CHANGELOG.md', paths: ['server', 'admin', 'contract', 'deploy', 'docker-compose.yml'] },
  // The contract is only published because the library needs it, so the two always go together.
  rust: {
    files: [['sdk/rust/Cargo.toml', crate], ['sdk/rust/Cargo.toml', new RegExp(`(dwell-contract = \\{ version = "=)${V}`)], ['contract/Cargo.toml', crate], lock('dwell'), lock('dwell-contract'), ['sdk/rust/README.md', new RegExp(`(^dwell = ")${V}`, 'm')]],
    changelog: 'sdk/rust/CHANGELOG.md', paths: ['sdk/rust', 'contract'],
  },
  web: { files: [['sdk/web/package.json', new RegExp(`("version": ")${V}`)]], changelog: 'sdk/web/CHANGELOG.md', paths: ['sdk/web'] },
  android: {
    files: [['sdk/android/build.gradle.kts', new RegExp(`(version = ")${V}`)], ['sdk/android/README.md', new RegExp(`(aiyu-ayaan:dwell:)${V}`)], ['sdk/android/README.md', new RegExp(`(aiyu-ayaan:dwell-feedback:)${V}`)]],
    changelog: 'sdk/android/CHANGELOG.md', paths: ['sdk/android'],
  },
};
const NONE = '0.0.0'; // never released
const MARKERS = ['major', 'feat', 'fix', 'stable', 'beta', 'alpha']; // the strongest first
const CHANNELS = ['alpha', 'beta'];

function parse(version: string): Version {
  const m = new RegExp(`^${V}$`).test(version) && /^(\d+)\.(\d+)\.(\d+)(?:-(\w+)\.(\d+))?$/.exec(version);
  if (!m) throw new Error(`"${version}" is not a version like 1.2.3 or 1.2.3-beta.1`);
  return { major: +m[1]!, minor: +m[2]!, patch: +m[3]!, channel: m[4] ?? '', count: +(m[5] ?? 0) };
}

function next(current: string, marker: string): string {
  const { major, minor, patch, channel, count } = parse(current);
  const base = `${major}.${minor}.${patch}`;
  switch (marker) {
    case 'major': return `${major + 1}.0.0`;
    case 'feat': return `${major}.${minor + 1}.0`;
    case 'fix': return `${major}.${minor}.${patch + 1}`;
    case 'stable':
      if (!channel) throw new Error(`!stable ends an alpha or beta, but ${current} is neither`);
      return base;
    case 'alpha': case 'beta':
      if (current === NONE) return `0.1.0-${marker}.1`;
      if (channel && CHANNELS.indexOf(channel) <= CHANNELS.indexOf(marker)) return `${base}-${marker}.${channel === marker ? count + 1 : 1}`;
      return `${major}.${minor}.${patch + 1}-${marker}.1`;
    default: throw new Error(`Unknown marker "${marker}"`);
  }
}

/** The markers at the start of a commit subject, for example "!feat(rust) !beta(web,android): ...". */
function markers(subject: string): { marker: string; parts: string[] }[] {
  const start = /^(?:\s*!\w+\([^)]*\))+/.exec(subject)?.[0] ?? '';
  return [...start.matchAll(/!(\w+)\(([^)]*)\)/g)]
    .map(([, marker, names]) => ({ marker: marker!, parts: names!.split(',').map((n) => n.trim()) }))
    .filter(({ marker, parts }) => (marker === 'skip' || MARKERS.includes(marker)) && parts.every((p) => p in PARTS));
}

/** The strongest marker for a part. "!skip" takes back the ones before it. Subjects are ordered from old to new. */
function asked(part: string, subjects: string[]): string | undefined {
  let found: string[] = [];
  for (const { marker, parts } of subjects.flatMap(markers)) {
    if (parts.includes(part)) found = marker === 'skip' ? [] : [...found, marker];
  }
  return MARKERS.find((m) => found.includes(m));
}

const git = (...args: string[]): string => execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' }).trim();
const read = (file: string): string => readFileSync(join(ROOT, file), 'utf8');

function inFiles(part: string): string {
  const [file, pattern] = PARTS[part]!.files[0]!;
  const found = pattern.exec(read(file))?.[2];
  if (!found) throw new Error(`${file}: no version found`);
  return found;
}

function plan(): { due: Record<string, string>; asked: Record<string, { from: string; to: string }> } {
  const result: ReturnType<typeof plan> = { due: {}, asked: {} };
  for (const part of Object.keys(PARTS)) {
    const from = inFiles(part);
    const tag = `${part}-v${from}`;
    const released = from !== NONE;
    // Not published yet, so nothing newer is prepared before that has worked.
    if (released && !git('tag', '--list', tag)) { result.due[part] = from; continue; }
    const marker = asked(part, git('log', '--reverse', '--format=%s', released ? `${tag}..HEAD` : 'HEAD').split('\n'));
    if (marker) result.asked[part] = { from, to: next(from, marker) };
  }
  return result;
}

function write(part: string, from: string, to: string): void {
  const { files, changelog, paths } = PARTS[part]!;
  for (const [file, pattern] of files) {
    const text = read(file);
    if (!pattern.test(text)) throw new Error(`${file}: nothing matches ${pattern}`);
    writeFileSync(join(ROOT, file), text.replace(pattern, (_, before: string) => before + to));
  }
  const changes = from === NONE ? '- First release.' : git('log', '--no-merges', '--format=- %s', `${part}-v${from}..HEAD`, '--', ...paths) || '- No changes in this part.';
  const old = existsSync(join(ROOT, changelog)) ? read(changelog) : '';
  writeFileSync(join(ROOT, changelog), `## ${to} (${new Date().toISOString().slice(0, 10)})\n\n${changes}\n${old && `\n${old}`}`);
}

function check(): void {
  const cases: [string, string, string][] = [
    [NONE, 'alpha', '0.1.0-alpha.1'], [NONE, 'beta', '0.1.0-beta.1'], [NONE, 'feat', '0.1.0'], [NONE, 'major', '1.0.0'],
    ['0.1.0-alpha.1', 'alpha', '0.1.0-alpha.2'], ['0.1.0-alpha.2', 'beta', '0.1.0-beta.1'], ['0.1.0-beta.9', 'beta', '0.1.0-beta.10'],
    ['0.1.0-beta.2', 'stable', '0.1.0'], ['0.1.0-beta.2', 'alpha', '0.1.1-alpha.1'], ['1.4.2', 'beta', '1.4.3-beta.1'],
    ['1.4.2', 'fix', '1.4.3'], ['1.4.2', 'feat', '1.5.0'], ['1.4.2', 'major', '2.0.0'],
  ];
  for (const [from, marker, to] of cases) strictEqual(next(from, marker), to, `${from} !${marker}`);
  throws(() => next('1.0.0', 'stable'));
  throws(() => parse('1.0.0-rc.1'));
  strictEqual(asked('android', ['!beta(android): x', '!feat(rust): y']), 'beta');
  strictEqual(asked('web', ['!beta(android): x', '!feat(rust): y']), undefined);
  strictEqual(asked('rust', ['!major(rust) !beta(web, android): x', '!fix(rust): y']), 'major');
  strictEqual(asked('android', ['!major(rust) !beta(web, android): x']), 'beta');
  strictEqual(asked('rust', ['!major(rust): x', '!skip(rust): not yet']), undefined);
  // A version on a registry can never be taken back, so a marker has to name its parts, and only those.
  deepStrictEqual(['!beta: x', '!beta(all): x', '!beta(web,phone): x', 'fix: says !beta(web)', 'fix(web): x', '!huge(web): x'].flatMap(markers), []);
  for (const [part, { files }] of Object.entries(PARTS)) {
    for (const [file, pattern] of files) strictEqual(pattern.exec(read(file)) !== null, true, `${part}: ${file} has no ${pattern}`);
  }
  console.log('The release rules work.');
}

function tag(part: string): void {
  const version = inFiles(part), { channel } = parse(version);
  const notes = read(PARTS[part]!.changelog).split(/^## .*$/m)[1]!.trim();
  // "Latest" on GitHub is the server, not the library that came last.
  const kind = channel ? ['--prerelease', '--latest=false'] : [`--latest=${part === 'server'}`];
  execFileSync('gh', ['release', 'create', `${part}-v${version}`, '--target', git('rev-parse', 'HEAD'), '--title', `${part} ${version}`, '--notes-file', '-', ...kind], { cwd: ROOT, input: notes, stdio: ['pipe', 'inherit', 'inherit'] });
}

const [command, name] = process.argv.slice(2);
if (command === 'check') check();
else if (command === 'plan') {
  const now = plan();
  console.log(JSON.stringify(now, null, 2));
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `due=${JSON.stringify(now.due)}\nasked=${Object.keys(now.asked).join(',')}\n`);
} else if (command === 'bump') {
  const now = Object.entries(plan().asked);
  for (const [part, { from, to }] of now) write(part, from, to);
  console.log(`Merging this publishes the versions below. A version on crates.io, npm or Maven Central cannot be taken back or used again.\n\n| Part | From | To |\n| --- | --- | --- |`);
  for (const [part, { from, to }] of now) console.log(`| ${part} | ${from === NONE ? 'not released' : from} | ${to} |`);
  console.log('\nThe changelogs in this pull request become the release notes. Every push to master writes this branch again, so edit them last.');
} else if (command === 'tag' && name && name in PARTS) tag(name);
else {
  console.error('node scripts/release.ts check | plan | bump | tag <part>');
  process.exitCode = 1;
}
