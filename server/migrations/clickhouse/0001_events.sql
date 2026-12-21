-- The month and the sorting use ts, the device's own time: it is the same in every copy of an event,
-- so copies meet and are merged. Impossible dates share one part.
CREATE TABLE IF NOT EXISTS events (
  app UInt32,
  name LowCardinality(String),
  ts DateTime64(3, 'UTC'),
  corrected DateTime64(3, 'UTC'),
  day Date,
  event_id UUID,
  install UUID,
  visitor UUID,
  session UUID,
  platform LowCardinality(String),
  version LowCardinality(String),
  country LowCardinality(String),
  region LowCardinality(String),
  city LowCardinality(String),
  props String
) ENGINE = ReplacingMergeTree
PARTITION BY if(ts >= '2020-01-01' AND ts < '2100-01-01', toYYYYMM(ts), 0)
ORDER BY (app, name, toDate(ts), visitor, event_id);

-- Who was active on which day and platform. It has no number of events on purpose: copies would count twice.
CREATE TABLE IF NOT EXISTS activity (
  app UInt32,
  day Date,
  visitor UUID,
  platform LowCardinality(String)
) ENGINE = ReplacingMergeTree
ORDER BY (app, day, visitor, platform);

CREATE MATERIALIZED VIEW IF NOT EXISTS activity_from_events TO activity AS
SELECT DISTINCT app, day, visitor, platform FROM events;
