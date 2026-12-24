-- device_at is the device's own time of the choice. Two choices of one device are compared by it, because it is the same on every retry.
-- person_id is who was signed in when the choice was made. Empty: nobody, so the choice belongs to the device.
ALTER TABLE consent ADD device_at timestamptz NOT NULL DEFAULT now(), ADD person_id bigint,
  ADD FOREIGN KEY (app_id, person_id) REFERENCES person (app_id, id) ON DELETE SET NULL (person_id);
CREATE INDEX ON consent (app_id, person_id);
-- The last no of a person, on any device. It outlives a later yes of somebody else on the same device.
CREATE TABLE refusal (
  app_id int NOT NULL,
  person_id bigint NOT NULL,
  purpose text NOT NULL CHECK (purpose IN ('analytics', 'promotions')),
  refused_at timestamptz NOT NULL,
  PRIMARY KEY (app_id, person_id, purpose),
  FOREIGN KEY (app_id, person_id) REFERENCES person (app_id, id) ON DELETE CASCADE
);
-- Where the no of a person counts: for all their visitors, except on a device where they, signed in, said yes after it.
CREATE VIEW refused_visitor AS
SELECT v.app_id, v.id AS visitor, r.purpose FROM refusal r JOIN visitor v ON v.app_id = r.app_id AND v.person_id = r.person_id
WHERE NOT EXISTS (SELECT FROM consent c WHERE c.app_id = v.app_id AND c.install_id = v.install_id AND c.purpose = r.purpose
  AND c.person_id = r.person_id AND c.agreed AND c.changed_at > r.refused_at AND c.changed_at > v.linked_at);

-- A deletion outlives the app and the person, and holds only hashes. Nothing filled this table before.
ALTER TABLE deletion DROP CONSTRAINT deletion_app_id_fkey, ALTER user_hash DROP NOT NULL, DROP visitors,
  ADD visitor_hashes bytea[] NOT NULL DEFAULT '{}',
  ADD whole_app boolean NOT NULL DEFAULT false,
  ADD due_at timestamptz NOT NULL DEFAULT now() + interval '2 days',
  ADD hidden_at timestamptz,                       -- no report shows it any more
  ADD settled_at timestamptz;                      -- hidden once more after the queue held nothing from before
CREATE INDEX ON deletion USING gin (visitor_hashes);
CREATE INDEX ON deletion (app_id, user_hash);
-- When the nightly work was last finished. One line.
CREATE TABLE nightly (only_one boolean PRIMARY KEY DEFAULT true CHECK (only_one), ran_at timestamptz NOT NULL DEFAULT now());
INSERT INTO nightly DEFAULT VALUES;
