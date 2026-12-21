-- name: retention, raw events
WITH p AS (SELECT DISTINCT coalesce(l.user_id::text, e.visitor::text) AS person, (ts AT TIME ZONE 'UTC')::date AS d FROM events e LEFT JOIN links l USING (visitor) WHERE project=1), a AS (SELECT person, min(d) AS f FROM p GROUP BY person) SELECT count(DISTINCT a.person), count(*) FILTER (WHERE p.d=f+1), count(*) FILTER (WHERE p.d=f+7), count(*) FILTER (WHERE p.d=f+30) FROM a JOIN p USING (person) WHERE f <= '2026-11-20'
-- name: retention, daily table
WITH p AS (SELECT DISTINCT coalesce(l.user_id::text, e.visitor::text) AS person, day AS d FROM activity e LEFT JOIN links l USING (visitor) WHERE project=1), a AS (SELECT person, min(d) AS f FROM p GROUP BY person) SELECT count(DISTINCT a.person), count(*) FILTER (WHERE p.d=f+1), count(*) FILTER (WHERE p.d=f+7), count(*) FILTER (WHERE p.d=f+30) FROM a JOIN p USING (person) WHERE f <= '2026-11-20'
-- name: active people per day, daily table
SELECT count(*), sum(n) FROM (SELECT day, count(DISTINCT coalesce(l.user_id::text, e.visitor::text)) AS n FROM activity e LEFT JOIN links l USING (visitor) WHERE project=1 GROUP BY day) x
-- name: funnel across platforms, 30 days
WITH e AS (SELECT coalesce(l.user_id::text, visitor::text) AS person, name, ts FROM events LEFT JOIN links l USING (visitor) WHERE project=1 AND ts >= '2026-11-21+00' AND name IN ('item_view','checkout_start','purchase_completed')), s1 AS (SELECT DISTINCT person FROM e WHERE name='item_view'), s2 AS (SELECT DISTINCT b.person, b.ts FROM e a JOIN e b USING (person) WHERE a.name='item_view' AND b.name='checkout_start' AND b.ts >= a.ts AND b.ts <= a.ts + interval '7 days'), s3 AS (SELECT DISTINCT b.person FROM s2 a JOIN e b USING (person) WHERE b.name='purchase_completed' AND b.ts >= a.ts AND b.ts <= a.ts + interval '7 days') SELECT (SELECT count(*) FROM s1), (SELECT count(DISTINCT person) FROM s2), (SELECT count(*) FROM s3)
-- name: event by property, 30 days
SELECT props->>'format' AS f, count(*) FROM events WHERE project=1 AND name='document_exported' AND ts >= '2026-11-21+00' GROUP BY f ORDER BY f
-- name: events per day, 90 days
SELECT count(*), sum(n) FROM (SELECT (ts AT TIME ZONE 'UTC')::date d, count(*) n FROM events WHERE project=1 GROUP BY 1) x
-- name: one person, last 100 events
SELECT count(*) FROM (SELECT ts, name FROM events WHERE project=1 AND visitor IN (SELECT visitor FROM links WHERE user_id=4243) ORDER BY ts DESC LIMIT 100) x
