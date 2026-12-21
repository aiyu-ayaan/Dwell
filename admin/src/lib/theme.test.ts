import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseTheme, resolveTheme } from './theme.ts';

test('parseTheme accepts valid choices and defaults to system', () => {
  assert.equal(parseTheme('light'), 'light');
  assert.equal(parseTheme('dark'), 'dark');
  assert.equal(parseTheme('system'), 'system');
  assert.equal(parseTheme(null), 'system');
  assert.equal(parseTheme(undefined), 'system');
  assert.equal(parseTheme('sepia'), 'system');
});

test('resolveTheme honours explicit light and dark choices regardless of system preference', () => {
  assert.equal(resolveTheme('light', false), 'light');
  assert.equal(resolveTheme('light', true), 'light');
  assert.equal(resolveTheme('dark', false), 'dark');
  assert.equal(resolveTheme('dark', true), 'dark');
});

test('resolveTheme follows system preference when set to system', () => {
  assert.equal(resolveTheme('system', false), 'dark');
  assert.equal(resolveTheme('system', true), 'light');
});
