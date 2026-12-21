-- What people did in each visit. Reports about who did what read visits, which are fewer than events.
-- It has no number of events on purpose: copies would count twice.
ALTER TABLE visits ADD COLUMN IF NOT EXISTS names SimpleAggregateFunction(groupUniqArrayArray, Array(String));

ALTER TABLE visits_from_events MODIFY QUERY
SELECT app, day, visitor, session, platform, groupUniqArray(corrected) AS at, max((corrected, toString(version), toString(country))) AS last, groupUniqArray(toString(name)) AS names FROM events GROUP BY app, day, visitor, session, platform;

CREATE OR REPLACE VIEW person_visits AS
SELECT v.app AS app, v.day AS day, if(empty(l.person), v.visitor, l.person) AS visitor, v.session AS session, v.platform AS platform, v.at AS at, v.last AS last, v.names AS names
FROM visits AS v ANY LEFT JOIN links AS l ON l.app = v.app AND l.visitor = v.visitor;

-- Events from before this column. Doing it twice changes nothing, as in 0003.
INSERT INTO visits SELECT app, day, visitor, session, platform, [corrected], (corrected, toString(version), toString(country)), [toString(name)] FROM events;
