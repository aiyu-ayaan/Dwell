-- Android builds of an app: the ones the team allowed, and others that said they are this app. What a phone says can be
-- made up, so nothing is ever refused because of this table. It holds nothing about a device or a person.
CREATE TABLE android_build (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  package text NOT NULL,
  sha256 text NOT NULL,                -- of the signing certificate, 64 small hex digits
  allowed_at timestamptz,              -- null: only seen
  last_seen timestamptz,
  PRIMARY KEY (app_id, package, sha256)
);
