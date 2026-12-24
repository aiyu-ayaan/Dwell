-- A code from an authenticator app, asked for after the password. Without on_since it is being set up and not asked for yet.
CREATE TABLE second_factor (
  member_id int PRIMARY KEY REFERENCES team_member ON DELETE CASCADE,
  secret bytea NOT NULL,                           -- encrypted for this member, see secret.rs
  on_since timestamptz,
  last_step bigint NOT NULL DEFAULT 0              -- the 30 seconds of the last used code. Only later ones count, so a code works once
);
-- For somebody without the phone. A used one is deleted.
CREATE TABLE recovery_code (
  code_hash bytea PRIMARY KEY,
  member_id int NOT NULL REFERENCES second_factor ON DELETE CASCADE
);
CREATE INDEX ON recovery_code (member_id);
-- The password was right and the code is missing. This is not a session and opens nothing.
CREATE TABLE sign_in_step (
  token_hash bytea PRIMARY KEY,
  member_id int NOT NULL REFERENCES second_factor ON DELETE CASCADE,
  expires_at timestamptz NOT NULL
);
CREATE INDEX ON sign_in_step (member_id);
