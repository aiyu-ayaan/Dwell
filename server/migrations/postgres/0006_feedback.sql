-- What people write to the team. id comes from the device, so sending twice counts once.
CREATE TABLE feedback (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  id uuid NOT NULL,
  install uuid NOT NULL,
  kind text NOT NULL CHECK (kind IN ('problem', 'idea', 'rating', 'other')),
  score smallint CHECK (score BETWEEN 1 AND 5),
  message text NOT NULL,
  platform text NOT NULL,
  version text NOT NULL,
  country text NOT NULL,
  received_at timestamptz NOT NULL DEFAULT now(),
  done_at timestamptz,
  PRIMARY KEY (app_id, id)
);
CREATE INDEX ON feedback (received_at);
CREATE INDEX ON feedback (app_id, install);        -- export and deletion of one person
