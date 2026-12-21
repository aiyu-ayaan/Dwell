-- What the team calls a detail that an app sends with its events, the "props". Fields without a row here are shown too, under the name in the code.
CREATE TABLE field (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  key text NOT NULL CHECK (key <> ''),
  name text NOT NULL CHECK (name <> ''),
  about text NOT NULL DEFAULT '',
  unit text NOT NULL DEFAULT '',
  PRIMARY KEY (app_id, key)
);
