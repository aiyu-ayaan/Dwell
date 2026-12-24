-- The login service with which people sign in to an app, for example Firebase. Dwell then accepts the ID tokens that it makes.
-- The admin service reads its public keys and saves them here, because the intake cannot reach other computers.
CREATE TABLE app_login (
  app_id int PRIMARY KEY REFERENCES app ON DELETE CASCADE,
  kind text NOT NULL CHECK (kind IN ('firebase', 'auth0', 'keycloak', 'oidc')), -- only for the words on the screen
  issuer text NOT NULL,                            -- exactly as the service writes it into its tokens
  audiences text[] NOT NULL,                       -- a token has to be for one of these client IDs
  keys jsonb NOT NULL,                             -- the last ones that could be read. They stay while the service is down
  keys_at timestamptz NOT NULL DEFAULT now(),      -- when these keys were asked for
  tried_at timestamptz NOT NULL DEFAULT now(),     -- the last attempt, also one that failed
  wanted_at timestamptz                            -- a token named a key that is not here
);
