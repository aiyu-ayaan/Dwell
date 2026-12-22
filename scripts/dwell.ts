// One command for each job. Run them with pnpm from the repository root:
//   pnpm dev     Dwell run from this folder, no image or page build, pages change while you type. http://localhost:4321
//   pnpm start   the whole product in Docker, as it will run in production. https://localhost:8443
//   pnpm stop    stops it. The data stays
//   pnpm demo    adds three made-up apps to the running "pnpm dev"
//   pnpm test    everything that has to pass before a commit
//   pnpm bench   how long reports take with 10 million events
// "dev" and "demo" use the databases of docker-compose.local.db.yml. "start" has other data.
import { spawn, spawnSync } from 'node:child_process';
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
const ADDRESS = 'https://localhost:8443', DEV_ADDRESS = 'http://localhost:4321', LOCAL = ['compose', '-f', 'docker-compose.local.yml'], DB = ['compose', '-f', 'docker-compose.local.db.yml'];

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

/** The key of .env. Without one a fixed key, so stored secrets still open next time. It is only for the local databases. */
function devKey() {
  if (existsSync(`${root}/.env`)) process.loadEnvFile(`${root}/.env`);
  env.DWELL_SECRET_KEY = process.env.DWELL_SECRET_KEY || Buffer.alloc(32, 'dwell-dev').toString('base64');
}

/** The databases in Docker, from ready images. The services and the pages run here. */
function dev() {
  packages();
  run('docker', [...DB, 'up', '-d', '--wait']);
  run('cargo', ['build', '-p', 'dwell-server']);
  devKey();
  env.DWELL_PUBLIC_URL = DEV_ADDRESS; // sign-in and changes work only from this address
  env.ASTRO_DEV_BACKGROUND = '1'; // Astro would leave for the background when an AI tool starts it
  env.ASTRO_TELEMETRY_DISABLED = '1';
  const server = `${env.CARGO_TARGET_DIR ?? `${root}/target`}/debug/dwell-server`;
  run(server, ['migrate']);
  const running = [
    ...['intake', 'admin', 'writer'].map(service => spawn(server, [service], { cwd: root, env, stdio: 'inherit' })),
    spawn('node_modules/.bin/astro', ['dev'], { cwd: `${root}/admin`, env, stdio: 'inherit' }),
  ];
  const end = () => { for (const child of running) child.kill(); };
  for (const child of running) child.on('exit', code => { if (code) process.exitCode = 1; end(); }).on('error', error => { console.error(error.message); process.exitCode = 1; end(); });
  process.on('SIGINT', end); process.on('SIGTERM', end);
  console.log(`\nOpen ${DEV_ADDRESS}\nA change in admin/src shows at once. After a change in Rust, start this again.\nCtrl+C ends it. The databases run until "pnpm stop".\n`);
}

/** The whole product on one address. Afterwards everything runs in the background. */
function start() {
  if (!existsSync(`${root}/.env`)) {
    const secrets: Record<string, string> = { POSTGRES_PASSWORD: randomBytes(24).toString('hex'), CLICKHOUSE_PASSWORD: randomBytes(24).toString('hex'), DWELL_SECRET_KEY: randomBytes(32).toString('base64') };
    writeFileSync(`${root}/.env`, readFileSync(`${root}/.env.example`, 'utf8').replace(/^(\w+)=$/gm, (line, name: string) => name in secrets ? `${name}=${secrets[name]}` : line), { mode: 0o600 });
    console.log('Made .env with new passwords. Keep it: without it the data cannot be opened.');
  }
  run('./deploy/make-cert.sh', []);
  run('docker', [...LOCAL, 'up', '-d', '--build', '--wait', '--remove-orphans']);
  console.log(`\nOpen ${ADDRESS}. The first person signs up and is the owner. The browser warns about the certificate, because this computer made it.`);
}

function demo() {
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone, server = (...args: string[]) => read('cargo', ['run', '-q', '-p', 'dwell-server', '--', ...args]);
  devKey();
  const made = [['fieldnote', 'Fieldnote', 'web,desktop,android'], ['scan', 'Scan', 'android'], ['boards', 'Boards', 'web,desktop']].map(([id, name, platforms]) => {
    const [, app, key] = server('create-app', name, platforms, zone).match(/app (\d+), key (\w+)/)!;
    return `${id}=${key}=${server('sign-in-key', app).trim()}`;
  });
  run('node', ['deploy/demo.ts', DEV_ADDRESS, ...made]);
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
  // The libraries. Each package has its own store, or pnpm would mix up their links.
  const web = `${root}/sdk/web`;
  if (env.PNPM_CONFIG_VIRTUAL_STORE_DIR) env.PNPM_CONFIG_VIRTUAL_STORE_DIR = `${homedir()}/.cache/dwell-sdk-web`;
  if (!existsSync(`${web}/node_modules`)) run('pnpm', ['install', '--frozen-lockfile'], web);
  run('pnpm', ['test'], web);
  if (process.env.ANDROID_HOME) run('./gradlew', ['test', 'lint'], `${root}/sdk/android`);
  else console.log('\nThe Android library was not tested: ANDROID_HOME is not set.');
}

const jobs: Record<string, () => unknown> = { dev, start, demo, test, bench, stop: () => { run('docker', [...LOCAL, 'down', '--remove-orphans']); run('docker', [...DB, 'down']); } };
const [job] = process.argv.slice(2);
(jobs[job] ?? (() => stop('Use: pnpm dev, start, stop, demo, test or bench')))();
