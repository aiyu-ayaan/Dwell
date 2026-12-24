# Team access

Status: built, with its screens. The server part is tested since 2026-12-21, the second factor since 2026-12-25. This is about the company's team. The users of its apps never sign in to Dwell.

## Roles

| | Viewer | Editor | Owner |
| --- | --- | --- | --- |
| See an app and its keys | Yes | Yes | Yes |
| Change an app, add and revoke keys | | Yes | Yes |
| Add an app | | | Yes |
| People, invites, login services, audit log | | | Yes |

- A person has a role for **all apps**, also later ones, or roles for **single apps**, or both. The higher one counts.
- Nobody is the owner of a single app.
- An app that somebody may not see answers "not found", as if it did not exist.
- Roles are read from the database for each request, so a change counts at once.
- The last owner cannot be removed or lose the role.

The rules are in one place, [access.rs](../../server/src/admin/access.rs). A new action is a new line there, and a new route is a new line in the table of [tests/admin/access.rs](../../server/tests/admin/access.rs), which tries every route with every role.

## Adding people

1. The first owner: `docker compose run --rm migrate invite-owner you@example.com` prints a link.
2. An owner enters an email address and a role and gets a link to pass on. Dwell sends no email.
3. The person opens the link and chooses a password or a login service.

A link works once and for 7 days. Only its hash is stored. The token stands behind `#`, so it reaches no log. For somebody who cannot sign in any more, an owner makes a new link, which also ends their old sessions when it is used. If no owner can sign in, `invite-owner` helps again.

## Second factor

For people who sign in with a password. It is optional, and each person switches it on under "Your account". On the screens it is called "Two-step sign-in". Login services ask for their own second factor, so Dwell does not ask again after them.

- **Codes** come from an authenticator app: TOTP (RFC 6238) with SHA-1, 6 digits and 30 seconds, because many apps ignore other choices. The code before and the one after also count, for clocks that differ.
- **Switching on** needs the password and one code from the app. It ends all other sessions.
- **A code works once.** Dwell remembers the last used 30 seconds and accepts only later ones, also when two requests come at the same moment.
- **Ten recovery codes** are shown once, when it is switched on. Each works once in place of a code from the app. New ones can be made with password and code, and the old ones then stop.
- **Signing in:** after the right password there is no session yet, only a step that lasts 10 minutes and opens nothing but the question for the code. A new password ends open steps.
- **Switching off** needs the password and a code, or a recovery code.

**Without the phone and the recovery codes:** an owner resets it on the team page. This ends the person's sessions and stands in the change log. Make sure first who is asking. An owner cannot do this for themselves, because then a session alone would be enough. The last owner uses the server: `docker compose run --rm migrate reset-second-factor you@example.com`.

| Way to a session | With a second factor |
| --- | --- |
| Password | Asks for the code |
| New link from an owner or from `invite-owner`, with a password | Sets the password, ends the sessions, then asks for the code |
| New link with a login service | Refused, and the link stays usable with a password. Otherwise a link and any account at the service would replace the code |
| Changing the password while signed in | Keeps the person signed in. The session already passed the code |
| Password made by an owner | Only for new people, who cannot have a second factor yet |
| Login service that is already connected | No code from Dwell |

## Login services

An owner adds a service with a client ID and secret from its settings page, and enters there the callback address that Dwell returns.

| Kind | Where to create it | Notes |
| --- | --- | --- |
| `google` | Google Cloud console, OAuth client, web application | |
| `microsoft` | Entra admin center, app registration | `tenant` limits it to one company. Secrets run out: `PUT /api/providers/{id}` |
| `slack` | api.slack.com/apps, scopes `openid`, `email`, `profile` | |
| `github` | Settings, Developer settings, OAuth apps | `issuer` for a company's own GitHub server |
| `oidc` | Okta, Auth0, Keycloak, GitLab and others with OpenID Connect | `issuer` is its address. The client must send its secret in the body (`client_secret_post`) |

**A login alone gives no access.** A service is connected to a person by an invite link or while signed in, never by a matching email address. Some services let people enter any address, so matching would let a stranger in.

Removing a service disconnects everybody from it. Whoever has no password then needs a new link.

An owner may enter an address in the company's own network, for example its Keycloak. This is the exception to the rule that Dwell does not reach private addresses. It counts only for the sign-in of the team. The login service of an app can be entered by an editor, so it is limited to the public internet and `LOGIN_NETWORKS`.

## Protection

| Against | Protection |
| --- | --- |
| Reading traffic | Only HTTPS, TLS 1.2 and 1.3. HTTP only sends browsers on |
| A copied database | Passwords with Argon2id, tokens as hashes, client secrets encrypted with XChaCha20-Poly1305. `DWELL_SECRET_KEY` is not in the database |
| A changed database | A client secret opens only for the service and client it was entered for |
| Guessing codes | 10 attempts in 15 minutes for each person, over all sign-ins, the account page and all copies of the service |
| A copied database, second factor | The secret for the app is encrypted and opens only for its member. Recovery codes are 80 random bits, stored as hashes |
| Guessing passwords | 10 attempts in 15 minutes for each email address, and a limit for each network address. Unknown addresses get the same answer after the same work |
| Other websites using the cookie | `SameSite=Lax`, and changes only from `DWELL_PUBLIC_URL` |
| Stolen or mixed-up logins | State tied to the browser and used once, PKCE, nonce, issuer, audience and expiry checked |
| Forgotten sessions | End after 7 days without use, or 30 days. A new password ends all others |

**Not encrypted by Dwell:** traffic between the containers, which stays in a Docker network without a way in or out, and the files of the databases. Use an encrypted disk for those. If a database moves to another machine, its connection needs TLS, which is not built.

**A limit to know:** somebody can lock the password sign-in of an address for 15 minutes by guessing. Login services still work. Somebody who knows the password can do the same with the code. Who is asked for a code has entered the right password, which cannot be hidden.

**If `DWELL_SECRET_KEY` is lost,** codes from the app stop working. Recovery codes still do.

## API

All under `/api`, JSON, with the session cookie. Changes need the `Origin` header, which browsers send. Errors are `{"error": "text for the person"}`.

| Request | Does | Who |
| --- | --- | --- |
| `GET /sign-in` | Lists the login services | All |
| `POST /sign-in` `{email, password}` | Signs in: 204. With a second factor: 200 `{second_factor: true}`, no session, and a cookie for the next request | All |
| `POST /sign-in/code` `{code}` | Signs in with a code from the app or a recovery code: 204. 400 wrong or used, 401 the step is missing or too old, 429 too many | After the password |
| `POST /sign-in/{id}/start` `{invite?}` | Returns `url` of the service to go to | All |
| `GET /sign-in/{id}/callback` | Way back. Goes to `/` or `/sign-in?error=` `not-connected`, `already-connected`, `second-factor`, `try-again`, `failed` | All |
| `POST /invites/accept` `{token, name, password}` | Joins the team. Answers like `POST /sign-in` | With a link |
| `POST /sign-out` | Ends the session | All |
| `GET /me` | The person, roles, connected services, `second_factor`, and `recovery_codes`, the number left | Signed in |
| `PUT /me/password` `{old, new}` | Changes the password | Signed in |
| `POST /me/second-factor` | Begins the setup: `{secret, link, qr: {size, path}}` | Signed in |
| `PUT /me/second-factor` `{password, code}` | Switches it on: `{recovery_codes: [...]}` | Signed in |
| `DELETE /me/second-factor` `{password, code}` | Switches it off | Signed in |
| `POST /me/second-factor/recovery-codes` `{password, code}` | New recovery codes: `{recovery_codes: [...]}` | Signed in |
| `POST`, `DELETE /me/providers/{id}` | Connects or disconnects a service | Signed in |
| `GET /apps`, `POST /apps` `{name, platforms, time_zone}` | Lists or adds apps | By role |
| `GET`, `POST /apps/{id}/keys`, `DELETE /apps/{id}/keys/{key}` | Keys | By role |
| `POST`, `DELETE /apps/{id}/server-key` | Makes the secret key for the company's backend, shown once, or switches it off. A new one replaces the old one at once | By role |
| `GET`, `PUT /apps/{id}/privacy` `{anonymous}` | Whether devices are forgotten after each visit. `GET` also gives how many devices said yes and no | By role |
| `GET /overdue-deletions` | Deletions that should be finished: app, number, since when | Signed in, for the apps they may see |
| `GET /team`, `PUT`, `DELETE /team/{id}` `{role, apps}` | People. `apps` is app ID to role | Owner |
| `POST /team/invites` `{email, role, apps}`, `DELETE /team/invites/{id}` | Invites | Owner |
| `POST /team/{id}/new-link` | A new way in for somebody | Owner |
| `DELETE /team/{id}/second-factor` | Resets the second factor of somebody else | Owner |
| `POST /providers` `{kind, client_id, client_secret, name?, issuer?, tenant?}`, `PUT`, `DELETE /providers/{id}` | Login services | Owner |
| `GET /audit` | The newest 200 changes | Owner |

## Not built

A second factor as a duty for the whole team (open, for the owner to decide), passkeys, email sending, sign-in for scripts, SAML, and groups from a company directory.
