-- An app is one product. Its web, desktop and Android versions are its platforms.
CREATE TABLE app (
  id int GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  name text NOT NULL CHECK (name <> ''),
  time_zone text NOT NULL DEFAULT 'UTC',           -- a day in reports follows this
  location_detail text NOT NULL DEFAULT 'city' CHECK (location_detail IN ('off', 'country', 'region', 'city')),
  shares_accounts boolean NOT NULL DEFAULT false,  -- the same user ID means the same person in all apps that share
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE app_platform (
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  platform text NOT NULL CHECK (platform IN ('web', 'desktop', 'android')),
  PRIMARY KEY (app_id, platform)
);
-- Public keys: they are inside the apps. They can send data and never read it.
CREATE TABLE app_key (
  key text PRIMARY KEY,
  app_id int NOT NULL REFERENCES app ON DELETE CASCADE,
  created_at timestamptz NOT NULL DEFAULT now(),
  revoked_at timestamptz
);
CREATE INDEX ON app_key (app_id);
