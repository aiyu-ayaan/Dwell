// One command for each job. Run them with pnpm from the repository root:
//   pnpm dev     the whole product in Docker, and pages change while you type
//   pnpm start   the same with built pages, as it will run in production
//   pnpm stop    stops it. The data stays
//   pnpm demo    adds three made-up apps
//   pnpm test    everything that has to pass before a commit
//   pnpm bench   how long reports take with 10 million events
// All but the last two use one address, https://localhost:8443, and the same data.
import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, readFileSync, statfsSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url)).slice(0, -1), env: NodeJS.ProcessEnv = { ...process.env };
// Windows disks cannot hold the names and links that cargo and pnpm make, so those go to the home folder. ntfs3, and NTFS through FUSE.
if ([0x7366746e, 0x65735546].includes(statfsSync(root).type)) {
  env.CARGO_TARGET_DIR ??= `${homedir()}/.cache/dwell-target`;
  env.PNPM_CONFIG_VIRTUAL_STORE_DIR ??= `${homedir()}/.cache/dwell-admin`;
}
// For docker-compose.dev.yml: whoever starts it owns the files that Astro writes.
env.PWD = root; env.DWELL_UID = String(process.getuid?.() ?? 1000); if (env.PNPM_CONFIG_VIRTUAL_STORE_DIR) env.DWELL_MODULES = env.PNPM_CONFIG_VIRTUAL_STORE_DIR;
const ADDRESS = 'https://localhost:8443', LOCAL = ['compose', '-f', 'docker-compose.local.yml'], DEV = [...LOCAL, '-f', 'docker-compose.dev.yml'], DB = ['compose', '-f', 'docker-compose.local.db.yml'];

function run(program: string, args: string[], cwd = root) {
  const r = spawnSync(program, args, { cwd, env, stdio: 'inherit' });
  if (r.error) stop(`${program} could not start: ${r.error.message}`);
  if (r.status) stop(`"${program} ${args.join(' ')}" failed`);
}
function read(program: string, args: string[]): string {
  const r = spawnSync(program, args, { cwd: root, env, encoding: 'utf8' });
  if (r.status !== 0) stop(r.stderr || `${program} failed`);
  return r.stdout;
}
function stop(why: string): never { console.error(`\n${why}`); process.exit(1); }
const packages = () => { if (!existsSync(`${root}/admin/node_modules`)) run('pnpm', ['install', '--frozen-lockfile'], `${root}/admin`); };

/** The whole product on one address. Afterwards everything runs in the background. */
function product(files: string[]) {
  if (!existsSync(`${root}/.env`)) {
    const secrets: Record<string, string> = { POSTGRES_PASSWORD: randomBytes(24).toString('hex'), CLICKHOUSE_PASSWORD: randomBytes(24).toString('hex'), DWELL_SECRET_KEY: randomBytes(32).toString('base64') };
    writeFileSync(`${root}/.env`, readFileSync(`${root}/.env.example`, 'utf8').replace(/^(\w+)=$/gm, (line, name: string) => name in secrets ? `${name}=${secrets[name]}` : line), { mode: 0o600 });
    console.log('Made .env with new passwords. Keep it: without it the data cannot be opened.');
  }
  run('./deploy/make-cert.sh', []);
  run('docker', [...files, 'up', '-d', '--build', '--wait']);
  run('docker', [...files, 'exec', '-T', 'nginx', 'nginx', '-s', 'reload']); // it reads its file only when told
}

function dev() {
  packages();
  product(DEV);
  run('docker', [...DEV, 'up', '-d', '--wait', 'pages']);
  console.log(`\nOpen ${ADDRESS}\nA change in admin/src shows at once. After a change in Rust, start this again.\nCtrl+C ends the live pages. Dwell itself runs until "pnpm stop".\n`);
  process.on('SIGINT', () => {}); // Ctrl+C ends the messages below, and then this goes on
  spawnSync('docker', [...DEV, 'logs', '--follow', '--no-log-prefix', '--tail', '0', 'pages'], { cwd: root, env, stdio: 'inherit' });
  run('docker', [...DEV, 'rm', '--stop', '--force', 'pages']);
}

function start() {
  product(LOCAL);
  console.log(`\nOpen ${ADDRESS}. The first person signs up and is the owner. The browser warns about the certificate, because this computer made it.`);
}

function demo() {
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone, server = (...args: string[]) => read('docker', [...LOCAL, 'exec', '-T', 'admin', 'dwell-server', ...args]);
  const made = [['fieldnote', 'Fieldnote', 'web,desktop,android'], ['scan', 'Scan', 'android'], ['boards', 'Boards', 'web,desktop']].map(([id, name, platforms]) => {
    const [, app, key] = server('create-app', name, platforms, zone).match(/app (\d+), key (\w+)/)!;
    return `${id}=${key}=${server('sign-in-key', app).trim()}`;
  });
  env.NODE_EXTRA_CA_CERTS = `${root}/deploy/certs/cert.pem`;
  run('node', ['deploy/demo.ts', ADDRESS, ...made]);
}

function bench() {
  run('docker', [...DB, 'up', '-d', '--wait']);
  run('cargo', ['build', '--release', '-p', 'dwell-server']);
  env.DWELL_SERVER ??= `${env.CARGO_TARGET_DIR ?? `${root}/target`}/release/dwell-server`; // set it to compare with another build
  run(env.DWELL_SERVER, ['migrate']);
  run('node', ['scripts/bench.ts', ...process.argv.slice(3)]);
}

function test() {
  packages();
  run('docker', [...DB, 'up', '-d', '--wait']);
  run('cargo', ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings']);
  run('cargo', ['test', '--workspace']);
  run('pnpm', ['test'], `${root}/admin`);
  run('pnpm', ['run', 'check'], `${root}/admin`);
  run('pnpm', ['build'], `${root}/admin`);
}

const jobs: Record<string, () => unknown> = { dev, start, demo, test, bench, stop: () => { run('docker', [...DEV, '--profile', 'pages', 'down']); run('docker', [...DB, 'down']); } };
const [job] = process.argv.slice(2);
(jobs[job] ?? (() => stop('Use: pnpm dev, start, stop, demo, test or bench')))();
