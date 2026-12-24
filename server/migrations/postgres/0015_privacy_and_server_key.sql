-- With this the company's backend exports and deletes people. Only the hash is kept, so it is shown once.
ALTER TABLE app ADD server_key_hash bytea UNIQUE;
-- Nothing is saved that would recognise a device at its next visit. Nobody can be linked.
ALTER TABLE app ADD anonymous boolean NOT NULL DEFAULT false;
