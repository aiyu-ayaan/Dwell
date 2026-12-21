import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readCode, startCode } from './code.ts';

test('a control is read with its own kind and built-in value', () => {
  assert.equal(readCode('web', 'limit', 'number', 20, []), 'const value = dwell.config.number("limit", 20);');
  assert.equal(readCode('desktop', 'limit', 'number', 20.5, []), 'let value = dwell.config().number("limit", 20.5);');
  assert.equal(readCode('android', 'limit', 'number', 20, []), 'val value = Dwell.config.double("limit", 20.0)');
  assert.equal(readCode('desktop', 'look', 'json', { a: [1] }, []), 'let value = dwell.config().json("look", serde_json::json!({"a":[1]}));');
  assert.equal(readCode('web', 'pdf', 'switch', false, ['plan']), 'dwell.setDetails({ "plan": … });\nconst value = dwell.config.bool("pdf", false);');
});
test('a text cannot end its quotes, or start a template in Kotlin', () => {
  assert.equal(readCode('android', 'price', 'text', '5 $x "a"', []), 'val value = Dwell.config.text("price", "5 \\$x \\"a\\"")');
  assert.match(startCode('android', 'https://d.example', 'app_1'), /url = "https:\/\/d\.example", appKey = "app_1"/);
});
test('the code asks for consent before the first event', () => {
  for (const p of ['web', 'desktop', 'android'] as const) { const code = startCode(p, 'https://d.example', 'app_1'); assert.ok(code.search(/set_?consent/i) < code.indexOf('document_exported')); }
});
