-- One row for each visit instead of one for each event, so that time spent, visits and versions are counted fast.
-- A copy of an event changes nothing: its time is in the list already. "last" is the newest event: time, version, country.
CREATE TABLE IF NOT EXISTS visits (
  app UInt32,
  day Date,
  visitor UUID,
  session UUID,
  platform LowCardinality(String),
  at SimpleAggregateFunction(groupUniqArrayArray, Array(DateTime64(3, 'UTC'))),
  last SimpleAggregateFunction(max, Tuple(DateTime64(3, 'UTC'), String, String))
) ENGINE = AggregatingMergeTree
ORDER BY (app, day, visitor, session, platform);

CREATE MATERIALIZED VIEW IF NOT EXISTS visits_from_events TO visits AS
SELECT app, day, visitor, session, platform, groupUniqArray(corrected) AS at, max((corrected, toString(version), toString(country))) AS last FROM events GROUP BY app, day, visitor, session, platform;

-- Events from before this table. Doing it twice changes nothing. Without GROUP BY, so that many events need no more memory: the table puts the rows together.
INSERT INTO visits SELECT app, day, visitor, session, platform, [corrected], (corrected, toString(version), toString(country)) FROM events;

-- As visits, but visitor is the person if somebody signed in.
CREATE VIEW IF NOT EXISTS person_visits AS
SELECT v.app AS app, v.day AS day, if(empty(l.person), v.visitor, l.person) AS visitor, v.session AS session, v.platform AS platform, v.at AS at, v.last AS last
FROM visits AS v ANY LEFT JOIN links AS l ON l.app = v.app AND l.visitor = v.visitor;
