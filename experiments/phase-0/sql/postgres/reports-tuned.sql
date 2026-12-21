-- name: retention, daily table
WITH p AS (SELECT v.person, day AS d FROM activity_n e JOIN visitors v ON v.vid=e.vid WHERE project=1 GROUP BY 1,2), a AS MATERIALIZED (SELECT person, min(d) AS f FROM p GROUP BY person) SELECT (SELECT count(*) FROM a WHERE f <= '2026-11-20'), count(*) FILTER (WHERE p.d=f+1), count(*) FILTER (WHERE p.d=f+7), count(*) FILTER (WHERE p.d=f+30) FROM a JOIN p USING (person) WHERE f <= '2026-11-20'
-- name: active people per day, daily table
SELECT count(*), sum(n) FROM (SELECT day, count(*) n FROM (SELECT day, person FROM activity_n e JOIN visitors v ON v.vid=e.vid WHERE project=1 GROUP BY 1,2) y GROUP BY day) x
