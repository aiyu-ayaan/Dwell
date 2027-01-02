-- Where the team hears about new feedback. Not for the people who use the apps.
CREATE TABLE channel (
  id uuid PRIMARY KEY,
  kind text NOT NULL CHECK (kind IN ('discord', 'ntfy', 'email')),
  name text NOT NULL CHECK (name <> ''),
  config bytea NOT NULL,                           -- encrypted, see secret.rs: the address of a webhook is a secret too
  paused boolean NOT NULL DEFAULT false,
  next_at timestamptz NOT NULL DEFAULT now(),      -- not before this: a pause after each message, longer after each failure
  failures int NOT NULL DEFAULT 0,
  error text NOT NULL DEFAULT '',
  sent_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now()
);
-- What still has to be sent. Written together with the feedback, so nothing is lost while a service is down.
CREATE TABLE channel_waiting (
  channel_id uuid NOT NULL REFERENCES channel ON DELETE CASCADE,
  app_id int NOT NULL,
  feedback_id uuid NOT NULL,
  PRIMARY KEY (channel_id, app_id, feedback_id),
  FOREIGN KEY (app_id, feedback_id) REFERENCES feedback ON DELETE CASCADE
);
CREATE INDEX ON channel_waiting (app_id, feedback_id); -- deletion of feedback
