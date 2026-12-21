-- A control changes an app without an update. The first rule that fits decides, otherwise value.
CREATE TABLE control (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  key text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]{0,59}$'),
  kind text NOT NULL CHECK (kind IN ('switch', 'number', 'text', 'json')),
  name text NOT NULL CHECK (name <> ''),
  value jsonb NOT NULL,
  rules jsonb NOT NULL DEFAULT '[]',               -- see Rule in controls.rs
  off boolean NOT NULL DEFAULT false,              -- a switch that is off for everyone, its rules stay saved
  version int NOT NULL DEFAULT 1,                  -- two people cannot overwrite each other
  PRIMARY KEY (app_id, key)
);
-- The setting after each change. Undo saves the one before it again.
CREATE TABLE control_change (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  app_id int NOT NULL,
  key text NOT NULL,
  at timestamptz NOT NULL DEFAULT now(),
  member_id int REFERENCES team_member ON DELETE SET NULL,
  setting jsonb NOT NULL,
  FOREIGN KEY (app_id, key) REFERENCES control ON DELETE CASCADE
);
CREATE INDEX ON control_change (app_id, key, id);
