// One command for each job. Run them with pnpm from the repository root:
//   pnpm dev     databases in Docker, services with cargo, the admin app reloads by itself: http://localhost:4321
//   pnpm start   the whole product in Docker, as it will run in production: https://localhost:8443
//   pnpm stop    stops both. The data stays
//   pnpm demo    fills the product of "pnpm start" with three made-up apps. "pnpm demo dev" does it for "pnpm dev"
//   pnpm test    everything that has to pass before a commit
import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, readFileSync, statfsSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url)), env: NodeJS.ProcessEnv = { ...process.env };
// Windows disks cannot hold the names and links that cargo and pnpm make, so those go to the home folder. ntfs3, and NTFS through FUSE.
if ([0x7366746e, 0x65735546].includes(statfsSync(root).type)) {
  env.CARGO_TARGET_DIR ??= `${homedir()}/.cache/dwell-target`;
  env.PNPM_CONFIG_VIRTUAL_STORE_DIR ??= `${homedir()}/.cache/dwell-admin`;
}
const server = `${env.CARGO_TARGET_DIR ?? `${root}/target`}/debug/dwell-server`;
const LOCAL = ['compose', '-f', 'docker-compose.local.yml'], DB = ['compose', '-f', 'docker-compose.local.db.yml'];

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

async function dev() {
  packages();
  run('docker', [...DB, 'up', '-d', '--wait']);
  run('cargo', ['build', '-p', 'dwell-server']);
  run(server, ['migrate']);
  // The key is only for these databases, whose passwords are public too. Astro would leave for the background when an AI tool starts it.
  Object.assign(env, { ASTRO_DEV_BACKGROUND: '1', DWELL_PUBLIC_URL: 'http://localhost:4321', DWELL_SECRET_KEY: Buffer.from('only for development on localhost').subarray(0, 32).toString('base64') });
  const children: ChildProcess[] = [];
  const end = (code: number) => { for (const c of children) c.kill(); process.exit(code); };
  const start = (name: string, program: string, args: string[], cwd = root) => {
    const c = spawn(program, args, { cwd, env, stdio: 'inherit' }); children.push(c);
    c.on('error', e => { console.error(`${name}: ${e.message}`); end(1); });
    c.on('exit', code => { console.error(`${name} stopped`); end(code ?? 1); });
  };
  for (const name of ['intake', 'writer', 'admin']) start(name, server, [name]);
  start('admin app', 'pnpm', ['exec', 'astro', 'dev', '--port', '4321'], `${root}/admin`);
  for (const signal of ['SIGINT', 'SIGTERM'] as const) process.on(signal, () => end(0));
  // Said last, when it works, so it does not disappear above the messages of the services.
  while (!await fetch('http://localhost:4321/sign-in/').then(r => r.ok, () => false)) await new Promise(r => setTimeout(r, 300));
  console.log('\nOpen http://localhost:4321\nCtrl+C stops the services. After a change in Rust, start this again.\n');
}

function start() {
  if (!existsSync(`${root}/.env`)) {
    const secrets: Record<string, string> = { POSTGRES_PASSWORD: randomBytes(24).toString('hex'), CLICKHOUSE_PASSWORD: randomBytes(24).toString('hex'), DWELL_SECRET_KEY: randomBytes(32).toString('base64') };
    writeFileSync(`${root}/.env`, readFileSync(`${root}/.env.example`, 'utf8').replace(/^(\w+)=$/gm, (line, name: string) => name in secrets ? `${name}=${secrets[name]}` : line), { mode: 0o600 });
    console.log('Made .env with new passwords. Keep it: without it the data cannot be opened.');
  }
  run('./deploy/make-cert.sh', []);
  run('docker', [...LOCAL, 'up', '-d', '--build', '--wait']);
  run('docker', [...LOCAL, 'exec', '-T', 'nginx', 'nginx', '-s', 'reload']); // it reads its file only when told
  console.log('\nOpen https://localhost:8443. The first person signs up and is the owner. The browser warns about the certificate, because this computer made it.');
}

function demo(where = '') {
  const forDev = where === 'dev', apps = [['fieldnote', 'Fieldnote', 'web,desktop,android'], ['scan', 'Scan', 'android'], ['boards', 'Boards', 'web,desktop']];
  const made = apps.map(([id, name, platforms]) => {
    const args = ['create-app', name, platforms, Intl.DateTimeFormat().resolvedOptions().timeZone];
    return `${id}=${(forDev ? read(server, args) : read('docker', [...LOCAL, 'run', '--rm', '-T', 'migrate', ...args])).match(/app_\w+/)?.[0]}`;
  });
  env.NODE_EXTRA_CA_CERTS = `${root}/deploy/certs/cert.pem`;
  run('node', ['deploy/demo.ts', forDev ? 'http://127.0.0.1:18080' : 'https://localhost:8443', ...made]);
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

const jobs: Record<string, (arg?: string) => unknown> = { dev, start, demo, test, stop: () => { run('docker', [...LOCAL, 'down']); run('docker', [...DB, 'down']); } };
const [job, arg] = process.argv.slice(2);
(jobs[job] ?? (() => stop('Use: pnpm dev, start, stop, demo or test')))(arg);
