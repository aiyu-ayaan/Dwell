-- With this on, only Android builds that are on the list and prove it with Key Attestation are accepted.
ALTER TABLE app ADD COLUMN only_listed_builds boolean NOT NULL DEFAULT false;
-- Rows that were only seen came from headers, which anyone can make up.
DELETE FROM android_build WHERE allowed_at IS NULL;
