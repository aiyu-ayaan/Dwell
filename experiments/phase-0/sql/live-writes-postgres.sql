-- 1,000 new events, plus the daily table. Run once a second by pgbench.
WITH v AS (SELECT visitor, row_number() OVER () AS i FROM links TABLESAMPLE SYSTEM_ROWS(1000)),
n AS (INSERT INTO events SELECT 1, 'screen_view', '2026-12-20 12:00+00'::timestamptz + random() * interval '10 hours', gen_random_uuid(), visitor, 'web', '2.5.0', 'IN', i, 9000, '{"format":"pdf"}' FROM v
  ON CONFLICT DO NOTHING RETURNING project, (ts AT TIME ZONE 'UTC')::date AS day, visitor, platform)
INSERT INTO activity SELECT project, day, visitor, platform, count(*) FROM n GROUP BY 1,2,3,4
ON CONFLICT (project, day, visitor, platform) DO UPDATE SET events = activity.events + excluded.events;
