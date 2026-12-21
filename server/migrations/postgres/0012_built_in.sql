-- Everybody without a line of their own gets the value built into the app. The value stays saved, as with "off".
ALTER TABLE control ADD built_in boolean NOT NULL DEFAULT false;
