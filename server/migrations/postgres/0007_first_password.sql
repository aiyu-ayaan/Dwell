-- An owner made the password and has seen it. The person has to choose a new one before anything else.
ALTER TABLE team_member ADD must_change_password boolean NOT NULL DEFAULT false;
