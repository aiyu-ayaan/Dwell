-- No password: the person signs in with another service. No role: only the apps in app_role.
ALTER TABLE team_member ALTER password_hash DROP NOT NULL, ALTER role DROP NOT NULL;
CREATE TABLE app_role (
  member_id int NOT NULL REFERENCES team_member ON DELETE CASCADE,
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  role text NOT NULL CHECK (role IN ('editor', 'viewer')),
  PRIMARY KEY (member_id, app_id)
);
CREATE INDEX ON app_role (app_id);
-- Only hashes of tokens are stored, so a copy of the database signs nobody in.
CREATE TABLE session (
  token_hash bytea PRIMARY KEY,
  member_id int NOT NULL REFERENCES team_member ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  last_used timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON session (member_id);
-- With member_id it is a new way in for somebody who is already in the team.
CREATE TABLE invite (
  id int GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  token_hash bytea NOT NULL UNIQUE,
  email text NOT NULL,
  role text CHECK (role IN ('owner', 'editor', 'viewer')),
  apps jsonb NOT NULL DEFAULT '{}',                -- app ID to role
  member_id int REFERENCES team_member ON DELETE CASCADE,
  expires_at timestamptz NOT NULL
);
CREATE TABLE sign_in_provider (
  id int GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  kind text NOT NULL CHECK (kind IN ('google', 'microsoft', 'slack', 'github', 'oidc')),
  name text NOT NULL CHECK (name <> ''),
  issuer text NOT NULL,
  client_id text NOT NULL,
  client_secret bytea NOT NULL,                    -- encrypted, see secret.rs
  created_at timestamptz NOT NULL DEFAULT now()
);
-- subject is the service's own ID of the person. An email address is never used to find somebody.
CREATE TABLE identity (
  provider_id int NOT NULL REFERENCES sign_in_provider ON DELETE CASCADE,
  subject text NOT NULL,
  member_id int NOT NULL REFERENCES team_member ON DELETE CASCADE,
  PRIMARY KEY (provider_id, subject),
  UNIQUE (member_id, provider_id)
);
-- Somebody is at the other service now. Used once.
CREATE TABLE sign_in_attempt (
  state_hash bytea PRIMARY KEY,
  provider_id int NOT NULL REFERENCES sign_in_provider ON DELETE CASCADE,
  verifier text NOT NULL,
  nonce text NOT NULL,
  invite_id int REFERENCES invite ON DELETE CASCADE,
  member_id int REFERENCES team_member ON DELETE CASCADE,
  expires_at timestamptz NOT NULL
);
