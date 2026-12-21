-- Small integer IDs, the best case for PostgreSQL. Run after load.sh.
CREATE TABLE visitors AS SELECT row_number() OVER ()::int AS vid, a.visitor, coalesce(l.user_id, 10000000 + row_number() OVER ())::int AS person FROM (SELECT DISTINCT visitor FROM activity) a LEFT JOIN links l USING (visitor);
ALTER TABLE visitors ADD PRIMARY KEY (vid);
CREATE TABLE activity_n AS SELECT project, day, vid, platform, events FROM activity JOIN visitors USING (visitor) ORDER BY day, vid;
VACUUM ANALYZE visitors; VACUUM ANALYZE activity_n;
