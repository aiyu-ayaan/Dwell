-- A deleted control stays with its history, so a wrong click can be undone. Apps no longer get it.
ALTER TABLE control ADD removed_at timestamptz;
