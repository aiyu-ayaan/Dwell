import assert from 'node:assert/strict';
import { test } from 'node:test';
import { READY } from './ready.ts';
import { keyFor } from './words.ts';

test('ready-made fields have different names that developers can write', () => {
  assert.equal(new Set(READY.map(r => r.key)).size, READY.length);
  for (const r of READY) assert.equal(keyFor(r.key), r.key);
});
