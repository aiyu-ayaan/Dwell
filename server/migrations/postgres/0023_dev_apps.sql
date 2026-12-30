-- An app for emulators and local builds. Its numbers are never counted with the others.
ALTER TABLE app ADD COLUMN dev boolean NOT NULL DEFAULT false;
