-- The composite keys keep every link inside one app.
CREATE TABLE person (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  user_id text NOT NULL,                           -- the company's own ID
  traits jsonb NOT NULL DEFAULT '{}',
  created_at timestamptz NOT NULL DEFAULT now(),
  UNIQUE (app_id, user_id),
  UNIQUE (app_id, id)
);
CREATE TABLE install (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  id uuid NOT NULL,
  platform text NOT NULL,
  first_seen timestamptz NOT NULL DEFAULT now(),
  last_seen timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (app_id, id),
  FOREIGN KEY (app_id, platform) REFERENCES app_platform
);
-- One person on one install. person_id is set at sign-in and then never changes.
CREATE TABLE visitor (
  app_id int NOT NULL,
  id uuid NOT NULL,
  install_id uuid NOT NULL,
  person_id bigint,
  linked_at timestamptz,
  PRIMARY KEY (app_id, id),
  FOREIGN KEY (app_id, install_id) REFERENCES install ON DELETE CASCADE,
  FOREIGN KEY (app_id, person_id) REFERENCES person (app_id, id) ON DELETE CASCADE
);
CREATE INDEX ON visitor (app_id, person_id);
CREATE INDEX ON visitor (app_id, install_id);
-- Before sign-in consent belongs to the install. After it, a refusal on any install counts for the person.
CREATE TABLE consent (
  app_id int NOT NULL,
  install_id uuid NOT NULL,
  purpose text NOT NULL CHECK (purpose IN ('analytics', 'promotions')),
  agreed boolean NOT NULL,
  changed_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (app_id, install_id, purpose),
  FOREIGN KEY (app_id, install_id) REFERENCES install ON DELETE CASCADE
);
-- Deletions still to be finished in ClickHouse. visitors is emptied when done.
-- user_hash refuses late events of the person for 90 days, then the row is removed.
CREATE TABLE deletion (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  user_hash bytea NOT NULL,
  visitors uuid[] NOT NULL,
  requested_at timestamptz NOT NULL DEFAULT now(),
  finished_at timestamptz
);
CREATE INDEX ON deletion (requested_at) WHERE finished_at IS NULL;
