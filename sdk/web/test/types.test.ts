// Node only takes the types out, so the compiler has to look too. The Electron example is checked when its packages are installed and this one is built.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url)), electron = `${root}example/electron`;
const check = (folder: string) => { const { status, stdout, stderr } = spawnSync(process.execPath, [`${root}node_modules/typescript/bin/tsc`, '--noEmit', '-p', folder], { encoding: 'utf8' }); assert.equal(status, 0, stdout + stderr); };
test('the types', () => check(root));
test('the types of the Electron example', { skip: !(existsSync(`${electron}/node_modules`) && existsSync(`${root}dist`)) && 'its packages are not installed, or this one is not built' }, () => check(electron));
