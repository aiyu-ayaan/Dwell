-- The names of events that belong to an app, one list for all platforms. What the team calls them may be empty.
CREATE TABLE event (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  name text NOT NULL CHECK (name <> ''),
  title text NOT NULL DEFAULT '',
  about text NOT NULL DEFAULT '',
  PRIMARY KEY (app_id, name)
);
-- When the team started the list. Without it nothing is compared, so an app that already sends many names has no warnings at first.
ALTER TABLE app ADD events_listed_at timestamptz;
