-- name: retention, raw events
WITH p AS (SELECT if(dictHas('link_dict', visitor), toString(dictGet('link_dict','user_id',visitor)), toString(visitor)) AS person, toDate(ts) AS d FROM events WHERE project=1 GROUP BY person, d),
 a AS (SELECT person, min(d) AS f, groupArray(d) AS ds FROM p GROUP BY person)
SELECT countIf(f <= '2026-11-20') AS c, countIf(f <= '2026-11-20' AND has(ds, f+1)), countIf(f <= '2026-11-20' AND has(ds, f+7)), countIf(f <= '2026-11-20' AND has(ds, f+30)) FROM a
-- name: retention, daily table
WITH p AS (SELECT if(dictHas('link_dict', visitor), toString(dictGet('link_dict','user_id',visitor)), toString(visitor)) AS person, day AS d FROM activity WHERE project=1 GROUP BY person, d),
 a AS (SELECT person, min(d) AS f, groupArray(d) AS ds FROM p GROUP BY person)
SELECT countIf(f <= '2026-11-20') AS c, countIf(f <= '2026-11-20' AND has(ds, f+1)), countIf(f <= '2026-11-20' AND has(ds, f+7)), countIf(f <= '2026-11-20' AND has(ds, f+30)) FROM a
-- name: active people per day, daily table
SELECT count(), sum(n) FROM (SELECT day, uniqExact(if(dictHas('link_dict', visitor), toString(dictGet('link_dict','user_id',visitor)), toString(visitor))) AS n FROM activity WHERE project=1 GROUP BY day)
-- name: funnel across platforms, 30 days
SELECT countIf(l>=1), countIf(l>=2), countIf(l>=3) FROM (SELECT if(dictHas('link_dict', visitor), toString(dictGet('link_dict','user_id',visitor)), toString(visitor)) AS person, windowFunnel(604800)(toDateTime(ts), name='item_view', name='checkout_start', name='purchase_completed') AS l FROM events WHERE project=1 AND ts >= '2026-11-21' AND name IN ('item_view','checkout_start','purchase_completed') GROUP BY person)
-- name: event by property, 30 days
SELECT JSONExtractString(props,'format') AS f, count() FROM events WHERE project=1 AND name='document_exported' AND ts >= '2026-11-21' GROUP BY f ORDER BY f
-- name: events per day, 90 days
SELECT count(), sum(n) FROM (SELECT toDate(ts) d, count() n FROM events WHERE project=1 GROUP BY d)
-- name: events per day without repeats (FINAL)
SELECT count(), sum(n) FROM (SELECT toDate(ts) d, count() n FROM events FINAL WHERE project=1 GROUP BY d)
-- name: one person, last 100 events
SELECT count() FROM (SELECT ts, name FROM events WHERE project=1 AND visitor IN (SELECT visitor FROM links WHERE user_id=4243) ORDER BY ts DESC LIMIT 100)
