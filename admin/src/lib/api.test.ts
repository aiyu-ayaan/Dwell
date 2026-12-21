import { test } from 'node:test';
import assert from 'node:assert/strict';
import { reason, returnError } from './api.ts';

test('the reason of the server is shown, and an nginx page never is', () => {
  assert.equal(reason(400, '{"error":"The email address or password is wrong"}'), 'The email address or password is wrong.');
  for (const [status, body] of [[429, '<html>429</html>'], [503, ''], [404, '{}'], [500, 'null']] as const) assert.doesNotMatch(reason(status, body), /[<{]/);
});

test('a login service that failed always gives a text, and never one from the address', () => {
  assert.equal(returnError(''), '');
  assert.match(returnError('?error=not-connected'), /invite link/);
  assert.doesNotMatch(returnError('?error=<b>call us</b>'), /call us/);
});
