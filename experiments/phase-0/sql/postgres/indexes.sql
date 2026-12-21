SET timezone = 'UTC';
-- The unique index is what stops an event from counting twice.
CREATE UNIQUE INDEX ON events (event_id, ts);
CREATE INDEX ON events (project, name, ts);
CREATE INDEX ON events (visitor, ts);
CREATE TABLE activity AS SELECT project, (ts AT TIME ZONE 'UTC')::date AS day, visitor, platform, count(*) AS events FROM events GROUP BY 1,2,3,4;
ALTER TABLE activity ADD PRIMARY KEY (project, day, visitor, platform);
VACUUM ANALYZE events; ANALYZE activity; ANALYZE links;
