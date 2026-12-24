/** The login services an app can use. Each one asks only for what differs, and Dwell needs an issuer and the client IDs. */
export type LoginKind = 'firebase' | 'auth0' | 'keycloak' | 'oidc';
export type Login = { kind: LoginKind; issuer: string; audiences: string[] };
type Field = { id: string; label: string; example: string; help?: string };

const several = 'With several, for example one for each platform, put a comma between them.';
export const LOGINS: Record<LoginKind, { name: string; where: string; fields: Field[]; /** How an app gets its ID token. */ token: string }> = {
  firebase: { name: 'Firebase Authentication', where: 'In the Firebase console, under Project settings.', fields: [{ id: 'project', label: 'Project ID', example: 'my-app-12345' }], token: 'await user.getIdToken()   // Kotlin: user.getIdToken(false).await().token' },
  auth0: { name: 'Auth0', where: 'In the Auth0 dashboard, under Applications, in the settings of your app.', fields: [{ id: 'domain', label: 'Domain', example: 'my-company.eu.auth0.com' }, { id: 'client', label: 'Client ID', example: '', help: several }], token: '(await auth0.getIdTokenClaims()).__raw   // Kotlin: credentials.idToken' },
  keycloak: { name: 'Keycloak', where: 'In the Keycloak admin console.', fields: [{ id: 'address', label: 'Address of Keycloak', example: 'https://login.example.com' }, { id: 'realm', label: 'Realm', example: 'my-company' }, { id: 'client', label: 'Client ID', example: 'my-app', help: several }], token: 'keycloak.idToken' },
  oidc: { name: 'Another service', where: 'The service has to speak OpenID Connect and sign its ID tokens with RS256 or ES256. Most do.', fields: [{ id: 'issuer', label: 'Address of the service', example: 'https://login.example.com', help: 'Often called issuer.' }, { id: 'client', label: 'Client ID', example: 'my-app', help: `Tokens carry it as “aud”. ${several}` }], token: 'idToken   // the ID token of your login service, not the access token' },
};

const list = (text = '') => text.split(',').map(t => t.trim()).filter(Boolean);
const bare = (text = '') => text.trim().replace(/\/+$/, '');

export function toLogin(kind: LoginKind, v: Record<string, string>): Login {
  if (kind === 'firebase') return { kind, issuer: `https://securetoken.google.com/${encodeURIComponent(bare(v.project))}`, audiences: [bare(v.project)] };
  const audiences = list(v.client);
  if (kind === 'auth0') return { kind, issuer: `https://${bare(v.domain).replace(/^https?:\/\//, '')}/`, audiences };
  if (kind === 'keycloak') return { kind, issuer: `${bare(v.address)}/realms/${encodeURIComponent((v.realm ?? '').trim())}`, audiences };
  return { kind, issuer: (v.issuer ?? '').trim(), audiences };
}

/** What somebody entered, from what was saved. */
export function fromLogin({ kind, issuer, audiences }: Login): Record<string, string> {
  const client = audiences.join(', ');
  if (kind === 'firebase') return { project: audiences[0] ?? '' };
  if (kind === 'auth0') return { domain: bare(issuer).replace(/^https:\/\//, ''), client };
  if (kind === 'keycloak') { const at = issuer.lastIndexOf('/realms/'); return { address: issuer.slice(0, at), realm: decodeURIComponent(bare(issuer.slice(at + 8))), client }; }
  return { issuer, client };
}

/** For the developer: how the app says who signed in, without any change on the server of the company. */
export const loginCode = (kind: LoginKind) => `// After a sign-in, at each start while somebody is signed in, and again after the person agrees to be counted.
// It takes the ID token that ${kind === 'oidc' ? 'your login service' : LOGINS[kind].name} gives the app anyway. Your server needs no change.
const token = ${LOGINS[kind].token}
dwell.identify(token);      // Rust: dwell.identify(token);   Android: Dwell.identify(token)

// When somebody signs out. Otherwise two people on one computer become one.
dwell.reset();              // Rust: dwell.reset();           Android: Dwell.reset()`;
