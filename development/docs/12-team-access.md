# Team access

Status: the server part is built and tested since 2026-12-21. The screens are not. This is about the company's team. The users of its apps never sign in to Dwell.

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
| Guessing passwords | 10 attempts in 15 minutes for each email address, and a limit for each network address. Unknown addresses get the same answer after the same work |
| Other websites using the cookie | `SameSite=Lax`, and changes only from `DWELL_PUBLIC_URL` |
| Stolen or mixed-up logins | State tied to the browser and used once, PKCE, nonce, issuer, audience and expiry checked |
| Forgotten sessions | End after 7 days without use, or 30 days. A new password ends all others |

**Not encrypted by Dwell:** traffic between the containers, which stays in a Docker network without a way in or out, and the files of the databases. Use an encrypted disk for those. If a database moves to another machine, its connection needs TLS, which is not built.

**A limit to know:** somebody can lock the password sign-in of an address for 15 minutes by guessing. Login services still work.

## API

All under `/api`, JSON, with the session cookie. Changes need the `Origin` header, which browsers send. Errors are `{"error": "text for the person"}`.

| Request | Does | Who |
| --- | --- | --- |
| `GET /sign-in` | Lists the login services | All |
| `POST /sign-in` `{email, password}` | Signs in | All |
| `POST /sign-in/{id}/start` `{invite?}` | Returns `url` of the service to go to | All |
| `GET /sign-in/{id}/callback` | Way back. Goes to `/` or `/sign-in?error=` `not-connected`, `already-connected`, `try-again`, `failed` | All |
| `POST /invites/accept` `{token, name, password}` | Joins the team | With a link |
| `POST /sign-out` | Ends the session | All |
| `GET /me` | The person, roles, connected services | Signed in |
| `PUT /me/password` `{old, new}` | Changes the password | Signed in |
| `POST`, `DELETE /me/providers/{id}` | Connects or disconnects a service | Signed in |
| `GET /apps`, `POST /apps` `{name, platforms, time_zone}` | Lists or adds apps | By role |
| `GET`, `POST /apps/{id}/keys`, `DELETE /apps/{id}/keys/{key}` | Keys | By role |
| `POST`, `DELETE /apps/{id}/server-key` | Makes the secret key for the company's backend, shown once, or switches it off. A new one replaces the old one at once | By role |
| `GET`, `PUT /apps/{id}/privacy` `{anonymous}` | Whether devices are forgotten after each visit. `GET` also gives how many devices said yes and no | By role |
| `GET /overdue-deletions` | Deletions that should be finished: app, number, since when | Signed in, for the apps they may see |
| `GET /team`, `PUT`, `DELETE /team/{id}` `{role, apps}` | People. `apps` is app ID to role | Owner |
| `POST /team/invites` `{email, role, apps}`, `DELETE /team/invites/{id}` | Invites | Owner |
| `POST /team/{id}/new-link` | A new way in for somebody | Owner |
| `POST /providers` `{kind, client_id, client_secret, name?, issuer?, tenant?}`, `PUT`, `DELETE /providers/{id}` | Login services | Owner |
| `GET /audit` | The newest 200 changes | Owner |

## Not built

Screens, a second factor for passwords (a login service can ask for one), email sending, sign-in for scripts, SAML, and groups from a company directory.
