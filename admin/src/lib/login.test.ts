import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fromLogin, LOGINS, loginCode, toLogin, type LoginKind } from './login.ts';

test('each service asks for its own words and gives an issuer and client IDs', () => {
  const cases: [LoginKind, Record<string, string>, string, string[]][] = [
    ['firebase', { project: ' my-app ' }, 'https://securetoken.google.com/my-app', ['my-app']],
    ['auth0', { domain: 'https://us.auth0.com/', client: 'a, b,' }, 'https://us.auth0.com/', ['a', 'b']],
    ['keycloak', { address: 'https://id.example/auth/', realm: 'My team', client: 'a' }, 'https://id.example/auth/realms/My%20team', ['a']],
    ['oidc', { issuer: 'https://id.example/', client: 'a' }, 'https://id.example/', ['a']],
  ];
  for (const [kind, entered, issuer, audiences] of cases) {
    const made = toLogin(kind, entered);
    assert.deepEqual(made, { kind, issuer, audiences });
    assert.deepEqual(Object.keys(fromLogin(made)), LOGINS[kind].fields.map(f => f.id));
    assert.deepEqual(toLogin(kind, fromLogin(made)), made, 'what was saved can be edited');
  }
});
test('a part that is missing gives no service by accident', () => { assert.deepEqual(toLogin('auth0', {}).audiences, []); });
test('the developer is told about signing in and out', () => { for (const kind of Object.keys(LOGINS) as LoginKind[]) assert.match(loginCode(kind), /identify\(token\)[\s\S]*reset\(\)/); });
