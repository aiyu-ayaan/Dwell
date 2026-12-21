import { test } from 'node:test';
import assert from 'node:assert/strict';
import { change, dayName, keyFor, say, sayRule } from './words.ts';

test('a rule in words', () => {
  const all = { platforms: [], from: null, below: null, countries: [], percent: 100, value: true };
  assert.equal(sayRule(all), 'Everyone');
  assert.equal(sayRule({ ...all, platforms: ['web', 'android'], percent: 50 }), 'Web or Android, 50% of people');
  assert.equal(sayRule({ ...all, platforms: ['web'], from: '2.4', below: '3', countries: ['DE'] }), 'Web, versions from 2.4 to before 3, Germany');
});
test('names for developers fit the server', () => {
  for (const [name, key] of [['Export to PDF!', 'export_to_pdf'], ['3 Größe', 'gro_e'], ['日本', ''], ['a'.repeat(80), 'a'.repeat(60)]]) assert.equal(keyFor(name), key);
});
test('numbers and days', () => {
  assert.equal(change(12, 10), 20); assert.equal(change(5, 0), null);
  assert.equal(dayName('2026-12-21'), 'Mon 21 Dec'); assert.equal(say(false), 'Off'); assert.equal(say(0), '0');
});
