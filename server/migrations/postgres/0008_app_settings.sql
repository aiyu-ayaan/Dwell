-- An https address, or a small picture as a data address.
ALTER TABLE app ADD icon text;
-- What a control does, in the words of the team, and what stands behind a number, for example MB.
ALTER TABLE control ADD about text NOT NULL DEFAULT '', ADD unit text NOT NULL DEFAULT '';
