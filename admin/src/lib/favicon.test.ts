import { test } from 'node:test';
import assert from 'node:assert/strict';
import { letterIcon } from './favicon.ts';

test('the tab icon has the first letter, whatever stands in the name', () => {
  const drawn = (name: string) => decodeURIComponent(letterIcon(name, '#000', '#fff'));
  assert.match(drawn('findex'), />F<\/text>/);
  assert.match(drawn('<b>'), />&#60;<\/text>/);
  assert.match(drawn('  '), />\?<\/text>/);
});
