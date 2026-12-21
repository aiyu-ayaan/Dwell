-- A copy of the links in PostgreSQL. Events keep the visitor they had, and a report looks up the person.
CREATE TABLE IF NOT EXISTS links (
  app UInt32,
  visitor UUID,
  person UUID
) ENGINE = ReplacingMergeTree
ORDER BY (app, visitor);

-- As events and activity, but visitor is the person if somebody signed in. ANY: a copy of a link changes nothing.
CREATE VIEW IF NOT EXISTS person_events AS
SELECT e.app AS app, e.name AS name, e.ts AS ts, e.corrected AS corrected, e.day AS day, e.event_id AS event_id, e.install AS install,
  if(empty(l.person), e.visitor, l.person) AS visitor, notEmpty(l.person) AS signed_in,
  e.session AS session, e.platform AS platform, e.version AS version, e.country AS country, e.region AS region, e.city AS city, e.props AS props
FROM events AS e ANY LEFT JOIN links AS l ON l.app = e.app AND l.visitor = e.visitor;

CREATE VIEW IF NOT EXISTS person_activity AS
SELECT a.app AS app, a.day AS day, if(empty(l.person), a.visitor, l.person) AS visitor, notEmpty(l.person) AS signed_in, a.platform AS platform
FROM activity AS a ANY LEFT JOIN links AS l ON l.app = a.app AND l.visitor = a.visitor;
