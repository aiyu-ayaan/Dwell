//! Numbers from ClickHouse. The definitions are in 03-features-and-design.md.
//! Everything counts distinct people, visits or events, so copies of an event that are not merged yet change nothing.
//! In person_events and person_activity `visitor` is the person, if somebody signed in. Otherwise it is one browser or installed app.
use super::{Admin, access::{Member, Permission}, error::Error};
use crate::clickhouse::ClickHouse;
use axum::{Json, extract::{Query, State}};
use chrono::{Days, NaiveDate, Utc};
use dwell_contract::Platform;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

/// A place with fewer people is not named.
pub const SMALL: u64 = 10;

#[derive(Deserialize)]
pub struct Range { days: Option<u64>, platform: Option<Platform>, app: Option<i32>,
    /// Only people who ever sent this value of a custom field: its key, and the value as JSON.
    sent: Option<String>, is: Option<String>,
    /// Without `app`: the development apps instead of the others.
    #[serde(default)] dev: bool }

/// One number of the overview. App 0 and platform "" mean all of them. The app is missing when there is only one.
#[derive(Deserialize)] struct Total { #[serde(default)] app: i32, platform: String, now: f64, before: f64, #[serde(default)] most: f64 }
/// Together 1: all days as one.
#[derive(Deserialize)] struct Spent { app: i32, platform: String, day: NaiveDate, together: u8, people: f64, now: f64, before: f64, most: f64, average: f64 }
#[derive(Deserialize)] struct OnDay { #[serde(default)] app: i32, platform: String, day: NaiveDate, value: f64 }
/// When people started: all of them (no day, no week), on a day, or in a week. How many could have come back after 1, 7 and 30 days, how many did, and how many did on the platform they started on.
#[derive(Deserialize)] struct Start { #[serde(default)] app: i32, platform: String, day: NaiveDate, week: NaiveDate, no_day: u8, no_week: u8, people: u64, now: f64, before: f64, could: [u64; 3], did: [u64; 3], same: [u64; 3], ever_could: [u64; 3], ever_did: [u64; 3], #[serde(flatten)] life: Life }
#[derive(Deserialize)] struct Now { now: u64 }
/// What the libraries send by themselves. It counts for time, visits and versions, but it is nothing that people did. "app_opened" is.
const BY_ITSELF: [&str; 3] = ["app_active", "app_closed", LOST];
const LOST: &str = "events_dropped";
/// Leaves those out of a query.
pub fn by_people() -> String { format!("name NOT IN ('{}')", BY_ITSELF.join("', '")) }

#[derive(Serialize, Deserialize)] struct Recent { app: i32, name: String, platform: String, at: i64 }
#[derive(Deserialize)] struct People { people: u64 }
#[derive(Serialize, Deserialize)] struct InApp { app: i32, people: u64 }
#[derive(Serialize, Deserialize)] struct Action { app: i32, name: String, #[serde(default)] platforms: Vec<String>, people: u64, #[serde(default)] times: u64, people_before: u64, #[serde(default)] days: Vec<u64> }
#[derive(Deserialize)] struct Lost { lost: u64 }
#[derive(Deserialize)] struct Times { app: i32, name: String, times: u64, platforms: Vec<String> }
#[derive(Deserialize)] struct ActionOn { app: i32, name: String, day: NaiveDate, people: u64, everyone: u64 }
#[derive(Serialize, Deserialize)] struct Version { app: i32, platform: String, version: String, people: u64 }
#[derive(Serialize, Deserialize, Clone)] struct Life { fresh: u64, known: u64, back: u64, quiet: u64 }
#[derive(Deserialize)] struct Reached { people: Vec<u64> }
#[derive(Serialize, Deserialize)] struct Path { path: Vec<String>, people: u64 }
#[derive(Serialize, Deserialize)] struct Place { place: String, people: u64 }

/// Days follow the app's time zone. The last one is today and not over yet.
/// shortcut: several apps together use the day of the one furthest ahead, compare each in its own days when teams have apps in far zones
fn period(zones: &[String], days: u64) -> (NaiveDate, NaiveDate, NaiveDate) {
    let today = zones.iter().map(|z| Utc::now().with_timezone(&z.parse().unwrap_or(chrono_tz::UTC)).date_naive()).max().unwrap_or_else(|| Utc::now().date_naive());
    let first = today - Days::new(days - 1);
    (first - Days::new(days), first, today)
}

fn check(range: &Range) -> Result<(u64, String), Error> {
    let days = range.days.unwrap_or(30);
    if ![7, 30, 90].contains(&days) { return Err(Error::Bad("Choose 7, 30 or 90 days")) }
    Ok((days, range.platform.map_or(String::new(), |p| format!(" AND platform = '{}'", p.name()))))
}

/// Which people sent a value, as a condition, and the texts that stand in it as {name:String}.
/// It is about people, not events or visits, and about all days: then every definition stays the same for a smaller group, also who is new and who comes back.
fn sent(range: &Range) -> Result<(String, Vec<(String, String)>), Error> {
    const VALUE: Error = Error::Bad("Choose a custom field and a value that is a text, a number, or yes or no");
    let (key, is) = match (&range.sent, &range.is) { (None, None) => return Ok((String::new(), vec![])), (Some(key), Some(is)) => (key, is), _ => return Err(VALUE) };
    let app = range.app.ok_or(Error::Bad("Choose one app, because a custom field belongs to an app"))?;
    if key.is_empty() || key.chars().count() > 100 { return Err(VALUE) }
    // 1 and 1.0 are the same number, and a text can be written in several ways. So values are compared, not what stands in the JSON.
    let (fits, is) = match serde_json::from_str(is).map_err(|_| VALUE)? {
        Value::String(text) => ("JSONExtractString(props, {sent:String}) = {is:String} AND JSONType(props, {sent:String}) = 'String'", text),
        Value::Number(n) => ("JSONExtractFloat(props, {sent:String}) = toFloat64({is:String}) AND JSONType(props, {sent:String}) IN ('Int64', 'UInt64', 'Double')", n.to_string()),
        Value::Bool(yes) => ("JSONExtractRaw(props, {sent:String}) = {is:String}", yes.to_string()),
        _ => return Err(VALUE),
    };
    Ok((format!(" AND visitor IN (SELECT visitor FROM person_events WHERE app = {app} AND props != '{{}}' AND {fits})"), vec![("param_sent".into(), key.clone()), ("param_is".into(), is)]))
}

/// The apps and days of a report. The texts are conditions for SQL and hold only numbers, dates, platforms and names of values.
/// `ch` has these values. `events` is the table to count events in: only a choice of people needs to know who they are.
struct Scope { ch: ClickHouse, events: &'static str,  apps: Vec<i32>, first: NaiveDate, before: NaiveDate, today: NaiveDate, days: u64, all: String }

/// None: this person has no app yet.
async fn scope(admin: &Admin, member: &Member, range: &Range) -> Result<Option<Scope>, Error> {
    let (days, only) = check(range)?;
    if let Some(app) = range.app { member.require_in(Permission::ReadApp, app)? }
    let (who, values) = sent(range)?;
    let (apps, zones): (Vec<i32>, Vec<String>) = sqlx::query_as::<_, (i32, String)>("SELECT id, time_zone FROM app WHERE $1::int IS NOT NULL OR dev = $2 ORDER BY id").bind(range.app).bind(range.dev).fetch_all(&admin.pg).await?
        .into_iter().filter(|(a, _)| member.role_in(*a).is_some() && range.app.is_none_or(|only| only == *a)).unzip();
    if apps.is_empty() { return if range.app.is_some() { Err(Error::NotFound) } else { Ok(None) } }
    let (before, first, today) = period(&zones, days);
    let all = format!("app IN ({}){only}{who}", apps.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
    Ok(Some(Scope { events: if who.is_empty() { "events" } else { "person_events" }, ch: admin.ch.with(values), apps, first, before, today, days, all }))
}

/// For other pages about the same people and days: the condition, and what to ask, because it knows the values in it.
pub async fn condition(admin: &Admin, member: &Member, range: &Range) -> Result<Option<(String, ClickHouse)>, Error> { Ok(scope(admin, member, range).await?.map(|s| (s.this(), s.ch))) }
pub async fn days(admin: &Admin, app: i32, range: &Range) -> Result<(NaiveDate, NaiveDate), Error> {
    let zone: String = sqlx::query_scalar("SELECT time_zone FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let (_, first, today) = period(&[zone], check(range)?.0);
    Ok((first, today))
}

impl Scope {
    fn single(&self) -> bool { self.apps.len() == 1 }
    fn both(&self) -> String { format!("{} AND day BETWEEN '{}' AND '{}'", self.all, self.before, self.today) }
    /// `whole` is everything, each platform and, unless there is only one, each app. With one app, "all apps" and that app are the same numbers.
    fn whole(&self) -> &str { if self.single() { "(), (platform)" } else { "(), (app), (platform)" } }
    /// Two requests of one dashboard ask this, and the same question at the same time is counted once. So it has what both need.
    fn people(&self) -> String {
        let (app, both, first, whole) = (if self.single() { "" } else { "app, " }, self.both(), self.first, self.whole());
        format!("SELECT {app}platform, uniqExactIf(visitor, day >= '{first}') AS now, uniqExactIf(visitor, day < '{first}') AS before, uniqExactIf(visitor, signed_in AND day >= '{first}') AS most FROM person_activity WHERE {both} GROUP BY GROUPING SETS ({whole})")
    }
    /// Who is new, still here, back or gone.
    fn life(&self) -> String {
        let (first, before) = (self.first, self.before);
        format!("countIf(here AND start >= '{first}') AS fresh, countIf(here AND start < '{first}' AND earlier) AS known, countIf(here AND start < '{first}' AND NOT earlier) AS back, countIf(arrayExists(d -> d >= '{before}' AND d < '{first}', seen) AS earlier AND NOT (arrayExists(d -> d >= '{first}', seen) AS here)) AS quiet")
    }
    /// As `people`, both requests ask this. `could` and `did` are about this period: only people whose first, seventh or thirtieth day after the start is in it and over.
    fn newcomers(&self) -> String {
        let Self { first, before, today, .. } = self;
        // In one app everybody starts once. Somebody with several apps starts in each.
        let (a, once, by_app) = if self.single() { ("", "countIf(", "") } else { ("a AS app, ", "uniqExactIf(visitor, ", ", (day, app)") };
        let days = |when: &dyn Fn(u8) -> String| [1, 7, 30].map(|n| format!("countIf({})", when(n))).join(", ");
        let (now, over) = (|n: u8| format!("start + {n} >= '{first}' AND start + {n} < '{today}'"), |n: u8| format!("start + {n} < '{today}'"));
        format!("SELECT {a}first_on AS platform, start AS day, toMonday(start) AS week, grouping(day) AS no_day, grouping(week) AS no_week, count() AS people, {once}start >= '{first}') AS now, {once}start BETWEEN '{before}' AND toDate('{first}') - 1) AS before,
            [{}] AS could, [{}] AS did, [{}] AS same, [{}] AS ever_could, [{}] AS ever_did, {} FROM {} GROUP BY GROUPING SETS ({}, (day), (day, platform){by_app}, (week))
            HAVING (no_day = 1 AND no_week = 1) OR day >= '{first}' OR week >= toMonday(toDate('{today}')) - 49",
            days(&now), days(&|n| format!("{} AND has(seen, start + {n})", now(n))), days(&|n| format!("{} AND has(marks, first + {n} * 4)", now(n))), days(&over), days(&|n| format!("{} AND has(seen, start + {n})", over(n))), self.life(), self.starts(), self.whole())
    }
    fn this(&self) -> String { format!("{} AND day BETWEEN '{}' AND '{}'", self.all, self.first, self.today) }
    /// Everybody with the day and platform they started on, and all their days.
    fn starts(&self) -> String { self.starts_in("app") }
    /// `a` is "app", or "0" to see somebody with several apps once.
    /// The day and the platform are one number in `marks`, so the smallest is the first day, and "android" before "web" on the same day. Four more is the same platform a day later.
    fn starts_in(&self, a: &str) -> String { format!("(SELECT {a} AS a, visitor, groupUniqArray(toUInt32(day) * 4 + indexOf(['android', 'desktop', 'web'], platform)) AS marks, arrayMin(marks) AS first, toDate(intDiv(first, 4)) AS start, ['android', 'desktop', 'web'][first % 4] AS first_on, arrayMap(m -> toDate(intDiv(m, 4)), marks) AS seen FROM person_activity WHERE {} AND day <= '{}' GROUP BY a, visitor)", self.all, self.today) }
}

/// Milliseconds of a person on a day, for each `part`: 0 is everything, 1 to 3 are the platforms, and four times its ID is an app (only with several `apps`). Two devices at the same time count once.
/// A break of more than 5 minutes between two events is not counted, and neither is what comes after the last event.
/// Each visit becomes its spans without a break. Rows of one visit that are not put together yet can miss the step from one to the other, which is `between`.
pub fn time(of: &str, apps: bool) -> String {
    let each_app = if apps { ", arrayMap(s -> s.5 * 4, spans)" } else { "" };
    format!("(SELECT part, day, visitor, if(part = 0, spans, arrayFilter(s -> s.4 = part OR s.5 * 4 = part, spans)) AS mine,
        if(length(mine) = length(arrayDistinct(mine.3)), [], arrayFlatten(arrayMap(a -> arrayMap(b -> (a.2, b.1), arrayFilter(b -> b.3 = a.3 AND b.1 > a.2 AND b.1 - a.2 <= 300000, mine)), mine))) AS between,
        toUInt32(if(length(mine) = 1, toUInt64(mine[1].2 - mine[1].1), toUInt64(assumeNotNull(arrayReduce('intervalLengthSum', arrayConcat(mine.1, between.1), arrayConcat(mine.2, between.2)))))) AS ms
        FROM (SELECT day, visitor, groupArray((span.1, span.2, visit, on, app)) AS spans FROM (
            SELECT app, day, visitor, indexOf(['web', 'desktop', 'android'], platform) AS on, cityHash64(app, session) AS visit, arraySort(arrayMap(t -> toUnixTimestamp64Milli(t), at)) AS times, arrayDifference(times) AS gaps,
                arrayJoin(if(arrayMax(gaps) <= 300000, [(times[1], times[-1])], arrayMap(s -> (s[1], s[-1]), arraySplit((t, gap) -> gap > 300000, times, gaps)))) AS span
            FROM person_visits WHERE {of}) GROUP BY day, visitor)
        ARRAY JOIN arrayDistinct(arrayConcat([toUInt64(0)], spans.4{each_app})) AS part)")
}
/// The platform of a `part`, as in the other reports.
pub const PART: &str = "['', 'web', 'desktop', 'android'][part % 4 + 1] AS platform";

/// People, new people, visits and typical time: together, for each app, for each platform, and day by day.
pub async fn overview(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    let Some(s) = scope(&admin, &member, &range).await? else { return Ok(Json(Value::Null)) };
    let (this, both, single, people, newcomers) = (s.this(), s.both(), s.single(), s.people(), s.newcomers());
    let Scope { ch, apps, first, today, .. } = s;
    let (app, sets, daily) = if single { ("", "GROUP BY GROUPING SETS ((), (platform))", "GROUP BY GROUPING SETS ((day), (day, platform))") } else { ("app, ", "GROUP BY GROUPING SETS ((), (app), (platform))", "GROUP BY GROUPING SETS ((day), (day, app), (day, platform))") };
    let ch = &ch;
    let totals = |sql: String| async move { ch.rows::<Total>(&sql).await };
    let by_day = |sql: String| async move { ch.rows::<OnDay>(&sql).await };
    let (people, visits, spent, day_visits, back, now, recent) = tokio::try_join!(
        totals(people),
        totals(format!("SELECT {app}platform, uniqExactIf(session, day >= '{first}') AS now, uniqExactIf(session, day < '{first}') AS before FROM person_visits WHERE {both} {sets}")),
        // Each person and day is one row here, so counting rows is counting people.
        async { ch.rows::<Spent>(&format!("SELECT toInt32(intDiv(part, 4)) AS app, {PART}, day, grouping(day) AS together, countIf(day >= '{first}') AS people, quantilesExactIf(0.5, 0.9)(ms, day >= '{first}') AS typical, typical[1] / 1000 AS now, quantileExactIf(0.5)(ms, day < '{first}') / 1000 AS before, typical[2] / 1000 AS most, ifNotFinite(avgIf(ms, day >= '{first}'), 0) / 1000 AS average FROM {} GROUP BY GROUPING SETS ((part), (part, day))", time(&both, !single))).await },
        by_day(format!("SELECT day, {app}platform, uniqExact(session) AS value FROM person_visits WHERE {this} {daily}")),
        async { ch.rows::<Start>(&newcomers).await },
        async { ch.rows::<Now>(&format!("SELECT uniqExact(visitor) AS now FROM person_visits WHERE {this} AND last.1 > now() - INTERVAL 5 MINUTE")).await },
        // Without the place: one person is fewer than ten.
        async { ch.rows::<Recent>(&format!("SELECT app, name, platform, toUnixTimestamp64Milli(corrected) AS at FROM person_events WHERE {this} AND {} AND day >= today() - 2 AND corrected BETWEEN now() - INTERVAL 1 DAY AND now() ORDER BY corrected DESC LIMIT 1 BY event_id LIMIT 4", by_people())).await },
    )?;

    let (whole, daily): (Vec<_>, Vec<_>) = spent.into_iter().partition(|t| t.together == 1);
    let people_map: HashMap<_, _> = people.iter().map(|t| ((t.app, t.platform.as_str()), (t.now, t.before, t.most))).collect();
    let visits_map: HashMap<_, _> = visits.iter().map(|t| ((t.app, t.platform.as_str()), (t.now, t.before, t.most))).collect();
    let spent_map: HashMap<_, _> = whole.iter().map(|t| ((t.app, t.platform.as_str()), (t.now, t.before, t.most, t.average))).collect();
    let back_map: HashMap<_, _> = back.iter().filter(|b| b.no_day == 1 && b.no_week == 1).map(|b| ((b.app, b.platform.as_str()), b)).collect();
    fn by_day_map(list: &[OnDay]) -> HashMap<(i32, &str, NaiveDate), f64> {
        list.iter().map(|x| ((x.app, x.platform.as_str(), x.day), x.value)).collect()
    }
    let day_visits_map = by_day_map(&day_visits);
    let day_people_map: HashMap<_, _> = daily.iter().map(|t| ((t.app, t.platform.as_str(), t.day), t.people)).collect();
    let day_fresh_map: HashMap<_, _> = back.iter().filter(|b| b.no_day == 0).map(|b| ((b.app, b.platform.as_str(), b.day), b.now)).collect();
    let day_spent_map: HashMap<_, _> = daily.iter().map(|t| ((t.app, t.platform.as_str(), t.day), t.now)).collect();

    let sum = |app: i32, platform: &str| {
        let (p, v, t) = (
            people_map.get(&(app, platform)).copied().unwrap_or((0.0, 0.0, 0.0)),
            visits_map.get(&(app, platform)).copied().unwrap_or((0.0, 0.0, 0.0)),
            spent_map.get(&(app, platform)).copied().unwrap_or((0.0, 0.0, 0.0, 0.0)),
        );
        let started = back_map.get(&(app, platform)).copied();
        let (f, back, same) = (started.map_or((0.0, 0.0), |b| (b.now, b.before)), started.map_or([None; 3], |b| shares(&b.could, &b.did)), started.map_or([None; 3], |b| shares(&b.could, &b.same)));
        json!({ "people": p.0, "signed_in": p.2, "fresh": f.0, "visits": v.0, "time": t.0, "most_time": t.2, "average_time": t.3, "back": back, "back_same": same, "before": { "people": p.1, "fresh": f.1, "visits": v.1, "time": t.1 } })
    };
    let days: Vec<NaiveDate> = first.iter_days().take_while(|d| *d <= today).collect();
    let line = |app: i32, platform: &str| {
        let values = |map: &HashMap<(i32, &str, NaiveDate), f64>| days.iter().map(|d| map.get(&(app, platform, *d)).copied().unwrap_or(0.0)).collect::<Vec<_>>();
        json!({ "people": values(&day_people_map), "fresh": values(&day_fresh_map), "visits": values(&day_visits_map), "time": values(&day_spent_map) })
    };
    let part = |app: i32, platform: &str| json!({ "app": app, "platform": platform, "sum": sum(app, platform), "days": line(app, platform) });
    let on: Vec<_> = ["web", "desktop", "android"].into_iter().filter(|p| people.iter().any(|t| t.platform == *p)).map(|p| part(0, p)).collect();
    let each: Vec<_> = apps.iter().map(|a| { let mut p = part(if single { 0 } else { *a }, ""); p["app"] = json!(a); p }).collect();
    Ok(Json(json!({ "days": days, "now": now.first().map_or(0, |n| n.now), "recent": recent, "all": part(0, ""),
        "apps": each, "platforms": on })))
}

/// What people do, who comes back, and which versions they have.
pub async fn usage(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    let Some(s) = scope(&admin, &member, &range).await? else { return Ok(Json(Value::Null)) };
    let (this, both, Scope { first, today, days, events, ch, .. }) = (s.this(), s.both(), &s);
    // What somebody did is one bit for each name, 64 in a number. Putting numbers together is much faster than putting lists of names together.
    let numbers = ch.rows::<People>(&format!("SELECT uniqExact(name) AS people FROM {events} WHERE {both}")).await?.first().map_or(0, |n| n.people + 1).div_ceil(64).max(1);
    // The first bit is for names that arrived after this list was read. Nothing counts it.
    let list = format!("(SELECT arraySlice(arraySort(groupUniqArray(toString(name))), 1, {numbers} * 64 - 1) FROM {events} WHERE {both}) AS list");
    let each = |of: &dyn Fn(u64) -> String| (0..numbers).map(of).collect::<Vec<_>>().join(", ");
    let did = format!("arrayMap(n -> indexOf(list, n), names) AS at, {}", each(&|i| format!("arraySum(n -> if(intDiv(n, 64) = {i}, bitShiftLeft(toUInt64(1), n % 64), 0), at) AS did{i}")));
    let together = |name: &str, when: &str| each(&|i| format!("groupBitOrIf(did{i}, {when}) AS {name}{i}"));
    let count = |name: &str| format!("sumForEach(arrayMap(i -> toUInt64(bitTest([{}][intDiv(i, 64) + 1], i % 64)), range(1, length(list) + 1)))", each(&|i| format!("{name}{i}")));
    let (people, mut actions, times, action_days, versions, starts, life, daily, lost) = tokio::try_join!(
        async { ch.rows::<Total>(&s.people()).await },
        async { ch.rows::<Action>(&format!("WITH {list} SELECT app, name, people, people_before FROM (SELECT app, {} AS now, {} AS old FROM (SELECT app, visitor, {}, {} FROM (SELECT app, visitor, day, {did} FROM person_visits WHERE {both}) GROUP BY app, visitor) GROUP BY app)
            ARRAY JOIN list AS name, now AS people, old AS people_before WHERE people > 0 ORDER BY people DESC, name LIMIT 103", count("now"), count("old"), together("now", &format!("day >= '{first}'")), together("old", &format!("day < '{first}'")))).await },
        // Without looking up the person, which this number does not need. An event is always in the same one of 64 parts, so they add up, and small parts are counted faster.
        async { ch.rows::<Times>(&format!("SELECT app, name, sum(n) AS times, arraySort(p -> indexOf(['web', 'desktop', 'android'], p), groupUniqArrayArray(p)) AS platforms FROM (SELECT app, name, uniqExact(event_id) AS n, groupUniqArray(platform) AS p FROM {events} WHERE {this} GROUP BY app, name, cityHash64(event_id) % 64) GROUP BY app, name")).await },
        async { ch.rows::<ActionOn>(&format!("WITH {list} SELECT app, name, day, people, everyone FROM (SELECT app, day, count() AS everyone, {} AS now FROM (SELECT app, day, visitor, {} FROM (SELECT app, visitor, day, {did} FROM person_visits WHERE {this}) GROUP BY app, day, visitor) GROUP BY app, day) ARRAY JOIN list AS name, now AS people WHERE people > 0", count("now"), together("now", "true"))).await },
        // The version somebody used last.
        async { ch.rows::<Version>(&format!("SELECT app, ['web', 'desktop', 'android'][on] AS platform, version, count() AS people FROM (SELECT app, on, visitor, max(last).2 AS version FROM (SELECT app, indexOf(['web', 'desktop', 'android'], platform) AS on, visitor, last FROM person_visits WHERE {this}) GROUP BY app, on, visitor) GROUP BY app, on, version ORDER BY app, on, people DESC, version LIMIT 200")).await },
        // Always the last 8 weeks. A share counts only people for whom that day is over.
        async { ch.rows::<Start>(&s.newcomers()).await },
        // Somebody with several apps is one person here, and so is somebody who uses several on one day.
        async { if s.single() { Ok(vec![]) } else { ch.rows::<Life>(&format!("SELECT {} FROM {}", s.life(), s.starts_in("0"))).await } },
        async { if s.single() { Ok(vec![]) } else { ch.rows::<People>(&format!("SELECT uniqExact(visitor) AS people FROM person_activity WHERE {this} GROUP BY day")).await } },
        // How many events devices had to throw away. They say so once they can send again.
        async { ch.rows::<Lost>(&format!("SELECT sum(n) AS lost FROM (SELECT any(JSONExtractUInt(props, 'full') + JSONExtractUInt(props, 'refused') + JSONExtractUInt(props, 'invalid')) AS n FROM {events} WHERE {this} AND name = '{LOST}' GROUP BY event_id)")).await },
    )?;
    // Only here, because a day with nothing else still counts as a day of use.
    actions.retain(|a| !BY_ITSELF.contains(&a.name.as_str()));
    let times: std::collections::HashMap<_, _> = times.iter().map(|t| ((t.app, t.name.as_str()), t)).collect();
    for a in &mut actions { if let Some(t) = times.get(&(a.app, a.name.as_str())) { (a.times, a.platforms) = (t.times, t.platforms.clone()) } }
    actions.sort_by(|a, b| (b.people, b.times).cmp(&(a.people, a.times)).then_with(|| a.name.cmp(&b.name)));
    let by_day: std::collections::HashMap<_, _> = action_days.iter().map(|d| ((d.app, d.name.as_str(), d.day), d.people)).collect();
    for a in &mut actions { a.days = first.iter_days().take_while(|d| d <= today).map(|d| by_day.get(&(a.app, a.name.as_str(), d)).copied().unwrap_or(0)).collect() }
    let mut weeks: Vec<_> = starts.iter().filter(|w| w.no_week == 0).collect();
    weeks.sort_by_key(|w| w.week);
    let weeks: Vec<_> = weeks.iter().map(|w| json!({ "week": w.week, "people": w.people, "back": shares(&w.ever_could, &w.ever_did) })).collect();
    let life = life.into_iter().next().or_else(|| starts.iter().find(|w| w.no_day == 1 && w.no_week == 1 && w.platform.is_empty()).map(|w| w.life.clone()));
    // With one app, each day is there once for each name.
    let of_day: HashMap<_, _> = action_days.iter().map(|d| (d.day, d.everyone)).collect();
    let each_day: u64 = if s.single() { of_day.values().sum() } else { daily.iter().map(|d| d.people).sum() };
    let now = |app: i32| people.iter().find(|p| p.app == app && p.platform.is_empty()).map_or(0, |p| p.now as u64);
    let app_people: Vec<_> = s.apps.iter().map(|a| InApp { app: *a, people: now(if s.single() { 0 } else { *a }) }).filter(|p| p.people > 0).collect();
    Ok(Json(json!({ "first": first, "last": today, "people": now(0), "app_people": app_people,
        "normal_day": each_day as f64 / *days as f64, "actions": actions, "versions": versions, "weeks": weeks, "life": life, "lost": lost.first().map_or(0, |l| l.lost) })))
}

#[derive(Deserialize)]
pub struct One { name: String, /** A custom field: its most common values, each day by day. */ by: Option<String> }
#[derive(Deserialize)] struct SentOn { raw: String, day: NaiveDate, together: u8, people: u64, times: u64 }
#[derive(Deserialize)] struct Done { platform: String, people: u64, times: u64, people_before: u64, times_before: u64 }
#[derive(Deserialize)] struct DoneOn { platform: String, day: NaiveDate, people: u64, times: u64 }

/// One thing people do in one app: how many people, how often, on which devices, and day by day.
pub async fn event(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>, Query(One { name, by }): Query<One>) -> Result<Json<Value>, Error> {
    if range.app.is_none() || by.as_ref().is_some_and(|b| b.chars().count() > 100) || name.is_empty() || name.chars().count() > 100 { return Err(Error::Bad("Choose an app and what people did")) }
    let s = scope(&admin, &member, &range).await?.ok_or(Error::NotFound)?;
    let (this, Scope { first, before, today, all, ch, .. }, values) = (s.this(), &s, [("param_name", name.as_str()), ("param_key", by.as_deref().unwrap_or(""))]);
    let (sums, daily, everyone, sent) = tokio::try_join!(
        async { ch.rows_with::<Done>(&format!("SELECT platform, uniqExactIf(visitor, day >= '{first}') AS people, uniqExactIf(event_id, day >= '{first}') AS times, uniqExactIf(visitor, day < '{first}') AS people_before, uniqExactIf(event_id, day < '{first}') AS times_before
            FROM person_events WHERE {all} AND day BETWEEN '{before}' AND '{today}' AND name = {{name:String}} GROUP BY GROUPING SETS ((), (platform))"), &values).await },
        async { ch.rows_with::<DoneOn>(&format!("SELECT platform, day, uniqExact(visitor) AS people, uniqExact(event_id) AS times FROM person_events WHERE {this} AND name = {{name:String}} GROUP BY GROUPING SETS ((day), (day, platform))"), &values).await },
        async { ch.rows::<People>(&format!("SELECT uniqExact(visitor) AS people FROM person_activity WHERE {this}")).await },
        async {
            if by.is_none() { return Ok(vec![]) }
            let from = format!("(SELECT visitor, event_id, day, JSONExtractRaw(props, {{key:String}}) AS raw FROM person_events WHERE {this} AND name = {{name:String}} AND JSONHas(props, {{key:String}}) AND raw != 'null')");
            ch.rows_with::<SentOn>(&format!("SELECT raw, day, grouping(day) AS together, uniqExact(visitor) AS people, uniqExact(event_id) AS times FROM {from} WHERE raw IN (SELECT raw FROM {from} GROUP BY raw ORDER BY uniqExact(visitor) DESC, uniqExact(event_id) DESC, raw LIMIT 3)
                GROUP BY GROUPING SETS ((raw), (raw, day)) ORDER BY together DESC, people DESC, times DESC, raw"), &values).await
        },
    )?;
    let sums_map: HashMap<&str, &Done> = sums.iter().map(|x| (x.platform.as_str(), x)).collect();
    let daily_map: HashMap<(&str, NaiveDate), &DoneOn> = daily.iter().map(|x| ((x.platform.as_str(), x.day), x)).collect();
    let sent_day_map: HashMap<(&str, NaiveDate), &SentOn> = sent.iter().filter(|x| x.together == 0).map(|x| ((x.raw.as_str(), x.day), x)).collect();
    let days: Vec<NaiveDate> = first.iter_days().take_while(|d| d <= today).collect();
    let part = |platform: &str| {
        let sum = sums_map.get(platform).copied();
        let line = |of: fn(&DoneOn) -> u64| days.iter().map(|d| daily_map.get(&(platform, *d)).copied().map_or(0, of)).collect::<Vec<_>>();
        json!({ "platform": platform, "people": sum.map_or(0, |x| x.people), "times": sum.map_or(0, |x| x.times), "before": { "people": sum.map_or(0, |x| x.people_before), "times": sum.map_or(0, |x| x.times_before) },
            "days": { "people": line(|x| x.people), "times": line(|x| x.times) } })
    };
    let on: Vec<_> = ["web", "desktop", "android"].into_iter().filter(|p| sums_map.get(*p).is_some_and(|x| x.people > 0)).map(part).collect();
    let split: Vec<_> = sent.iter().filter(|x| x.together == 1).map(|v| {
        let line = |of: fn(&SentOn) -> u64| days.iter().map(|d| sent_day_map.get(&(v.raw.as_str(), *d)).copied().map_or(0, of)).collect::<Vec<_>>();
        json!({ "value": serde_json::from_str(&v.raw).unwrap_or(Value::String(v.raw.clone())), "people": v.people, "times": v.times, "days": { "people": line(|x| x.people), "times": line(|x| x.times) } })
    }).collect();
    Ok(Json(json!({ "days": days, "everyone": everyone.first().map_or(0, |p| p.people), "all": part(""), "platforms": on, "values": split })))
}

/// In percent. None: nobody could have come back yet.
fn shares(could: &[u64; 3], did: &[u64; 3]) -> [Option<f64>; 3] { [0, 1, 2].map(|i| (could[i] > 0).then(|| (100.0 * did[i] as f64 / could[i] as f64).round())) }

#[derive(Deserialize)]
pub struct Steps { /// A list as JSON, because a name can hold any sign.
    steps: String, hours: u32 }

/// How many people get through all steps in this order. The time limit counts from the first step to the last.
pub async fn funnel(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>, Query(q): Query<Steps>) -> Result<Json<Value>, Error> {
    let steps: Vec<String> = serde_json::from_str(&q.steps).map_err(|_| Error::Bad("Choose the steps"))?;
    if !(2..=5).contains(&steps.len()) || steps.iter().any(|s| s.is_empty() || s.chars().count() > 100) { return Err(Error::Bad("Choose 2 to 5 steps")) }
    if !(1..=2160).contains(&q.hours) { return Err(Error::Bad("The time limit is between 1 hour and 90 days")) }
    if range.app.is_none() { return Err(Error::Bad("Choose an app")) }
    let s = scope(&admin, &member, &range).await?.ok_or(Error::NotFound)?;
    let names: Vec<String> = (0..steps.len()).map(|i| format!("param_s{i}")).collect();
    let values: Vec<(&str, &str)> = names.iter().map(String::as_str).zip(steps.iter().map(String::as_str)).collect();
    let conditions = (0..steps.len()).map(|i| format!("name = {{s{i}:String}}")).collect::<Vec<_>>().join(", ");
    let names = (0..steps.len()).map(|i| format!("{{s{i}:String}}")).collect::<Vec<_>>().join(", ");
    let counts = (1..=steps.len()).map(|i| format!("countIf(level >= {i})")).collect::<Vec<_>>().join(", ");
    // strict_increase: the same event is never two steps.
    let reached = s.ch.rows_with::<Reached>(&format!("SELECT [{counts}] AS people FROM (SELECT visitor, windowFunnel({}, 'strict_increase')(toUInt64(toUnixTimestamp64Milli(corrected)), {conditions}) AS level FROM person_events WHERE {} AND name IN ({names}) GROUP BY visitor)", u64::from(q.hours) * 3_600_000, s.this()), &values).await?;
    Ok(Json(json!(reached.into_iter().next().map_or(vec![0; steps.len()], |r| r.people))))
}

/// Where people use the apps, what they used first, and what they do there.
pub async fn devices(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    let Some(s) = scope(&admin, &member, &range).await? else { return Ok(Json(Value::Null)) };
    let (this, ch) = (s.this(), &s.ch);
    let order = |of: &str| format!("SELECT path, count() AS people FROM (SELECT visitor, arrayMap(x -> x.2, arraySort(groupArray((start, k)))) AS path FROM (SELECT visitor, toString({of}) AS k, min(corrected) AS start FROM person_events WHERE {this} GROUP BY visitor, k) GROUP BY visitor) GROUP BY path ORDER BY people DESC, path");
    let (people, by_platform, by_app, actions) = tokio::try_join!(
        async { ch.rows::<Total>(&format!("SELECT app, platform, uniqExact(visitor) AS now, 0 AS before FROM person_activity WHERE {this} GROUP BY GROUPING SETS ((), (app), (platform), (app, platform))")).await },
        async { ch.rows::<Path>(&order("platform")).await },
        async { ch.rows::<Path>(&order("app")).await },
        async { ch.rows::<Total>(&format!("SELECT app, concat(platform, ' ', name) AS platform, uniqExact(visitor) AS now, 0 AS before FROM person_events WHERE {this} AND {} GROUP BY app, platform, name ORDER BY now DESC LIMIT 300", by_people())).await },
    )?;
    let actions: Vec<_> = actions.iter().filter_map(|a| a.platform.split_once(' ').map(|(p, name)| json!({ "app": a.app, "platform": p, "name": name, "people": a.now }))).collect();
    Ok(Json(json!({ "people": people.iter().map(|t| json!({ "app": t.app, "platform": t.platform, "people": t.now })).collect::<Vec<_>>(), "platforms": by_platform, "apps": by_app, "actions": actions })))
}

#[derive(Deserialize)]
pub struct Where { country: Option<String>,
    /// Also name the countries with few people, without a number for each.
    #[serde(default)] small: bool }

/// Each person is in one place: the one of most days. So places add up to all people.
pub async fn places(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>, Query(at): Query<Where>) -> Result<Json<Value>, Error> {
    let Some(s) = scope(&admin, &member, &range).await? else { return Ok(Json(Value::Null)) };
    let inside = |name: &str, more: &str| format!("SELECT {name} AS place, uniqExact(day) AS days, visitor FROM person_events WHERE {}{more} GROUP BY visitor, place", s.this());
    let count = |from: String| format!("SELECT place, count() AS people FROM (SELECT argMax(place, (days, place)) AS place FROM ({from}) GROUP BY visitor) GROUP BY place ORDER BY people DESC, place");
    let home = format!("SELECT argMax(place, (days, place)) AS place, visitor FROM ({}) GROUP BY visitor", inside("country", ""));
    let rows = match &at.country {
        None => s.ch.rows::<Place>(&count(inside("country", ""))).await?,
        Some(c) if c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()) =>
            s.ch.rows(&count(inside("if(city = '', '', concat(city, '\n', region))", &format!(" AND country = '{c}' AND visitor IN (SELECT visitor FROM ({home}) WHERE place = '{c}')")))).await?,
        Some(_) => return Err(Error::Bad("Write the country with two letters")),
    };
    let (unknown, known): (Vec<_>, Vec<_>) = rows.into_iter().partition(|p| p.place.is_empty());
    let (mut named, mut hidden): (Vec<_>, Vec<_>) = known.into_iter().partition(|p| p.people >= SMALL);
    // One hidden place would be given away by the missing number.
    if hidden.len() == 1 && let Some(next) = named.pop() { hidden.push(next) }
    let sum = |list: &[Place]| list.iter().map(|p| p.people).sum::<u64>();
    let mut answer = json!({ "small": sum(&hidden), "unknown": sum(&unknown), "places": named });
    // Only countries, never cities. In the order of the alphabet, because the order by people would say who has more.
    if at.small && at.country.is_none() {
        let mut names: Vec<_> = hidden.iter().map(|p| &p.place).collect();
        names.sort();
        answer["small_places"] = json!(names);
    }
    Ok(Json(answer))
}
