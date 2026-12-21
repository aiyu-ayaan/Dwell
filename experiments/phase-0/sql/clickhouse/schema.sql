CREATE TABLE events (
  project UInt32, name LowCardinality(String), ts DateTime64(3, 'UTC'), corrected DateTime64(3, 'UTC'),
  event_id UUID, visitor UUID, platform LowCardinality(String), version LowCardinality(String),
  country LowCardinality(String), session UInt64, foreground_ms UInt32, props String
) ENGINE = ReplacingMergeTree PARTITION BY toYYYYMM(ts)
ORDER BY (project, name, toDate(ts), visitor, event_id);

CREATE TABLE links (visitor UUID, user_id UInt64) ENGINE = MergeTree ORDER BY visitor;
CREATE DICTIONARY link_dict (visitor UUID, user_id UInt64) PRIMARY KEY visitor
SOURCE(CLICKHOUSE(TABLE 'links' DB 'dwell')) LAYOUT(COMPLEX_KEY_HASHED()) LIFETIME(0);

-- One row per visitor, platform and day. The candidate for fast reports.
CREATE TABLE activity (project UInt32, day Date, visitor UUID, platform LowCardinality(String), events UInt64)
ENGINE = SummingMergeTree ORDER BY (project, day, visitor, platform);
CREATE MATERIALIZED VIEW activity_mv TO activity AS
SELECT project, toDate(ts) AS day, visitor, platform, count() AS events FROM events GROUP BY project, day, visitor, platform;
