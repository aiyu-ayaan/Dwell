-- Controls with the same word here pick the same people for their shares. Empty: each control picks its own.
ALTER TABLE control ADD share_group text NOT NULL DEFAULT '';
