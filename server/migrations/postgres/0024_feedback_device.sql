-- What device feedback was written on. Empty for older feedback and older libraries.
ALTER TABLE feedback ADD COLUMN system text NOT NULL DEFAULT '',
  ADD COLUMN system_version text NOT NULL DEFAULT '',
  ADD COLUMN device text NOT NULL DEFAULT '',
  ADD COLUMN language text NOT NULL DEFAULT '';
