import { test } from 'node:test';
import assert from 'node:assert/strict';
import { change, country, dayName, decimal, duration, idle, keyFor, nameField, newest, number, outOf, percent, rulesFor, say, sayChange, sayEvent, sayField, sayGets, sayRule, uncounted, when, deviceWords } from './words.ts';
import type { Rule } from './api.ts';
import { csv } from './csv.ts';
import { moves, sets } from './paths.ts';

const all: Rule = { platforms: [], from: null, below: null, countries: [], languages: [], systems: [], system_from: null, system_below: null, starts: null, ends: null, details: [], percent: 100, value: true, built_in: false };
test('a rule in words', () => {
  assert.equal(sayRule(all), 'Everyone');
  assert.equal(sayRule({ ...all, platforms: ['web', 'android'], percent: 50 }), 'Web or Android, 50% of people');
  assert.equal(sayRule({ ...all, platforms: ['web'], from: '2.4', below: '3', countries: ['DE'] }), 'Web, versions from 2.4 to before 3, Germany');
  assert.equal(sayRule({ ...all, languages: ['de', 'pt-BR'], systems: ['windows'], system_from: '10' }), 'German or Brazilian Portuguese, Windows version 10 or newer');
  assert.equal(sayRule({ ...all, details: [{ name: 'plan', how: 'is', values: ['pro', 'team'] }, { name: 'seats', how: 'from', values: ['5'] }], percent: 0.5 }), 'plan is pro or team, seats is at least 5, 0.5% of people');
  assert.match(sayRule({ ...all, starts: '2030-06-15T12:00:00Z', ends: '2031-06-15T12:00:00Z' }), /^from 15 Jun 2030, .*until 15 Jun 2031, /);
  assert.equal(sayGets({ value: 5, built_in: true }, 'MB'), 'The value built into the app');
});
test('lines without an effect', () => {
  const now = Date.parse('2027-01-02T00:00:00Z'), rules: Rule[] = [{ ...all, starts: '2027-01-03T00:00:00Z' }, { ...all, ends: '2027-01-02T00:00:00Z' }, { ...all, percent: 0 }, { ...all, platforms: ['web'] }, all, { ...all, platforms: ['web'] }];
  assert.deepEqual(rules.map((_, i) => idle(rules, i, now).split(' ').slice(0, 4).join(' ')), ['This line has not', 'This line has ended.', 'Nobody gets this, because', '', '', 'Never used: a line']);
  assert.deepEqual([all, { ...all, countries: ['DE'] }, { ...all, languages: ['de'] }].map(uncounted), [false, false, true]);
});
test('copying rules to an app with other devices', () => {
  const rule = all, on = (...platforms: ('web' | 'desktop' | 'android')[]) => ({ ...rule, platforms });
  assert.deepEqual(rulesFor([rule, on('web'), on('web', 'android')], ['android']), [rule, on('android')]);
});
test('names for developers fit the server', () => {
  for (const [name, key] of [['Export to PDF!', 'export_to_pdf'], ['3 Größe', 'gro_e'], ['日本', ''], ['a'.repeat(80), 'a'.repeat(60)]]) assert.equal(keyFor(name), key);
});
test('numbers and days', () => {
  assert.equal(change(12, 10), 20); assert.equal(change(5, 0), null);
  assert.equal(dayName('2026-12-21'), 'Mon 21 Dec'); assert.equal(say(false), 'Off'); assert.equal(say(0), '0');
});
test('times, names and shares', () => {
  assert.deepEqual([0, 59, 90, 3600, 4800].map(duration), ['0 sec', '59 sec', '2 min', '1 h', '1 h 20 min']);
  assert.deepEqual(['document_exported', 'openFile', '日本', '__'].map(n => sayEvent(n)), ['Document exported', 'Open file', '日本', '__']);
  assert.equal(newest(['2.9.1', '2.10.0', '2.9']), '2.10.0'); assert.equal(percent(1, 500), 'under 1%'); assert.equal(percent(0, 0), '0%'); assert.equal(say(50, 'MB'), '50 MB');
});
test('what the team calls it comes first', () => {
  const app = { event_names: { document_exported: 'Saved as a file' } };
  assert.deepEqual(['document_exported', 'open_file', 'constructor'].map(n => sayEvent(n, app)), ['Saved as a file', 'Open file', 'Constructor']);
});
test('values of custom fields', () => {
  assert.deepEqual([true, 1234.567, '', 'pdf', ['a']].map(v => sayField(v, 'MB')), ['Yes', '1,234.57 MB', 'No text', 'pdf', '["a"]']);
});
test('a sheet never runs a name', () => {
  assert.equal(csv([['Name', 'People'], ['=HYPERLINK("x")', 3], ['a,b', -2]]), `Name,People\r\n"'=HYPERLINK(""x"")",3\r\n"a,b",-2`);
});
test('people who use several', () => {
  const paths = [{ path: ['web', 'desktop'], people: 3 }, { path: ['desktop', 'web'], people: 2 }, { path: ['web'], people: 9 }, { path: ['web', 'desktop', 'android'], people: 1 }];
  assert.deepEqual(sets(paths, ['web', 'desktop', 'android']), [{ path: ['web'], people: 9 }, { path: ['web', 'desktop'], people: 5 }, { path: ['web', 'desktop', 'android'], people: 1 }]);
  assert.deepEqual(moves(paths), [{ path: ['web', 'desktop'], people: 4 }, { path: ['desktop', 'web'], people: 2 }, { path: ['desktop', 'android'], people: 1 }]);
});
test('a share in words', () => {
  assert.deepEqual([outOf(94, 100), outOf(1, 500), outOf(0, 0)], ['94 of 100', 'Under 1 of 100', '0 of 100']);
});
test('cached Intl formatters for numbers, dates and countries', () => {
  assert.equal(number(12345.6), '12,346');
  assert.equal(number(-0.1), '0');
  assert.equal(decimal(1234.567), '1,234.57');
  assert.equal(decimal(42), '42');
  assert.equal(country('US'), 'United States');
  assert.equal(country('DE'), 'Germany');
  assert.equal(country('not-a-code'), 'not-a-code');
  assert.match(when('2026-12-21T14:05:00Z'), /\d{1,2}\s[A-Z][a-z]{2}.*\d{2}:\d{2}/);
  assert.equal(nameField({ key: 'plan_tier', name: '' }), 'Plan tier');
  assert.equal(nameField({ key: 'plan_tier', name: 'Plan' }), 'Plan');
  assert.equal(sayChange('app.create'), 'Added an app');
  assert.equal(sayChange('custom.event'), 'custom.event');
});

test('the device of a piece of feedback, as far as it is known', () => {
  assert.deepEqual(deviceWords({ system: 'android', system_version: '17', device: 'Xiaomi 2201116SC', language: 'en-US' }), ['Android 17', 'Xiaomi 2201116SC', 'en-US']);
  assert.deepEqual(deviceWords({ system: 'windows', system_version: '', device: '', language: '' }), ['Windows']);
  assert.deepEqual(deviceWords({ system: '', system_version: '', device: '', language: '' }), []);
});
