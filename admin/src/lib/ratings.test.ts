import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Rating } from './api.ts';
import { rate, stars } from './ratings.ts';
import { looksDev } from './words.ts';

test('the average weighs every score by how often it was given', () => {
  const row = (score: number, count: number, recent: number): Rating => ({ app: 1, platform: 'web', score, count, recent });
  const rows = [row(5, 3, 0), row(5, 1, 0), row(2, 1, 1), row(1, 1, 0)];
  assert.deepEqual(rate(rows), { scores: [4, 0, 0, 1, 1], count: 6, average: 23 / 6 });
  assert.equal(stars(23 / 6), '3.8');
  assert.equal(stars(4), '4.0');
  assert.equal(rate(rows, 'recent').average, 2);
  assert.deepEqual(rate([]), { scores: [0, 0, 0, 0, 0], count: 0, average: null });
});

test('an app that is named like a development app is noticed', () => {
  for (const name of ['Findex (dev)', 'Tasker Dev', 'shop-dev', 'My development app']) assert.ok(looksDev(name), name);
  for (const name of ['Devices', 'Findex', 'Devon', 'Undev']) assert.ok(!looksDev(name), name);
});
