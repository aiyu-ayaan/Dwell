//! Numbers from ClickHouse. The definitions are in 03-features-and-design.md.
//! Everything counts distinct people, visits or events, so copies of an event that are not merged yet change nothing.
use super::{Admin, access::{Member, Permission}, error::Error};
use axum::{Json, extract::{Path, Query, State}};
use chrono::{Days, NaiveDate, Utc};
use dwell_contract::Platform;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

/// A place with fewer people is not named.
const SMALL: u64 = 10;

#[derive(Deserialize)]
pub struct Range { days: Option<u64>, platform: Option<Platform>, app: Option<i32> }

/// One number of the overview. App 0 and platform "" mean all of them.
#[derive(Deserialize)] struct Total { app: i32, platform: String, now: f64, before: f64, #[serde(default)] most: f64 }
#[derive(Deserialize)] struct OnDay { app: i32, platform: String, day: NaiveDate, value: f64 }
/// How many could have come back after 1, 7 and 30 days, and how many did.
#[derive(Deserialize)] struct Back { app: i32, platform: String, could: [u64; 3], did: [u64; 3] }
#[derive(Deserialize)] struct Now { now: u64 }
#[derive(Serialize, Deserialize)] struct Recent { app: i32, name: String, platform: String, at: i64 }
#[derive(Deserialize)] struct People { people: u64 }
#[derive(Serialize, Deserialize)] struct OnPlatform { platform: String, people: u64 }
#[derive(Serialize, Deserialize)] struct Action { name: String, people: u64, times: u64 }
#[derive(Serialize, Deserialize)] struct Version { platform: String, version: String, people: u64 }
#[derive(Serialize, Deserialize)] struct Country { country: String, people: u64 }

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

/// People, new people, visits and typical time: together, for each app, for each platform, and day by day.
pub async fn overview(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    let (days, only) = check(&range)?;
    if let Some(app) = range.app { member.require_in(Permission::ReadApp, app)? }
    let (apps, zones): (Vec<i32>, Vec<String>) = sqlx::query_as::<_, (i32, String)>("SELECT id, time_zone FROM app ORDER BY id").fetch_all(&admin.pg).await?
        .into_iter().filter(|(a, _)| member.role_in(*a).is_some() && range.app.is_none_or(|only| only == *a)).unzip();
    if apps.is_empty() { return if range.app.is_some() { Err(Error::NotFound) } else { Ok(Json(Value::Null)) } }
    let (before, first, today) = period(&zones, days);
    let scope = format!("app IN ({}){only}", apps.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
    let both = format!("{scope} AND day BETWEEN '{before}' AND '{today}'");
    let this = format!("{scope} AND day BETWEEN '{first}' AND '{today}'");
    let (sets, daily) = ("GROUP BY GROUPING SETS ((), (app), (platform))", "GROUP BY GROUPING SETS ((day), (day, app), (day, platform))");
    // Everybody with the day and platform they started on, and all their days.
    let starts = format!("(SELECT app AS a, visitor, min(day) AS start, argMin(platform, (day, platform)) AS first_on, groupUniqArray(day) AS seen FROM activity WHERE {scope} AND day <= '{today}' GROUP BY a, visitor)");
    // Seconds of a person on a day. A break of more than 5 minutes between two events is not counted, and neither is what comes after the last event.
    let time = |of: &str| format!("(SELECT app, platform, day, visitor, sum(part) AS seconds FROM (
        SELECT app, platform, day, visitor, session, arraySum(arrayFilter(gap -> gap <= 300000, arrayDifference(arraySort(groupArray(toUnixTimestamp64Milli(corrected)))))) / 1000 AS part FROM events WHERE {of} GROUP BY app, platform, day, visitor, session) GROUP BY app, platform, day, visitor)");
    let ch = &admin.ch;
    let totals = |sql: String| async move { ch.rows::<Total>(&sql).await };
    let by_day = |sql: String| async move { ch.rows::<OnDay>(&sql).await };
    // shortcut: this reads all events of two periods, add daily tables when the overview takes longer than a second
    let (people, fresh, visits, spent, day_people, day_fresh, day_visits, day_spent, back, now, recent) = tokio::try_join!(
        totals(format!("SELECT app, platform, uniqExactIf(visitor, day >= '{first}') AS now, uniqExactIf(visitor, day < '{first}') AS before FROM activity WHERE {both} {sets}")),
        totals(format!("SELECT a AS app, first_on AS platform, countIf(start >= '{first}') AS now, countIf(start < '{first}') AS before FROM {starts} WHERE start >= '{before}' {sets}")),
        totals(format!("SELECT app, platform, uniqExactIf(session, day >= '{first}') AS now, uniqExactIf(session, day < '{first}') AS before FROM events WHERE {both} {sets}")),
        totals(format!("SELECT app, platform, ifNotFinite(quantileExactIf(0.5)(seconds, day >= '{first}'), 0) AS now, ifNotFinite(quantileExactIf(0.5)(seconds, day < '{first}'), 0) AS before, ifNotFinite(quantileExactIf(0.9)(seconds, day >= '{first}'), 0) AS most FROM {} {sets}", time(&both))),
        by_day(format!("SELECT day, app, platform, uniqExact(visitor) AS value FROM activity WHERE {this} {daily}")),
        by_day(format!("SELECT start AS day, a AS app, first_on AS platform, count() AS value FROM {starts} WHERE start >= '{first}' {daily}")),
        by_day(format!("SELECT day, app, platform, uniqExact(session) AS value FROM events WHERE {this} {daily}")),
        by_day(format!("SELECT day, app, platform, quantileExact(0.5)(seconds) AS value FROM {} {daily}", time(&this))),
        // Only people whose first, seventh or thirtieth day after the start is in this period and over.
        async { ch.rows::<Back>(&format!("SELECT a AS app, first_on AS platform, [countIf(start + 1 >= '{first}' AND start + 1 < '{today}'), countIf(start + 7 >= '{first}' AND start + 7 < '{today}'), countIf(start + 30 >= '{first}' AND start + 30 < '{today}')] AS could,
            [countIf(start + 1 >= '{first}' AND start + 1 < '{today}' AND has(seen, start + 1)), countIf(start + 7 >= '{first}' AND start + 7 < '{today}' AND has(seen, start + 7)), countIf(start + 30 >= '{first}' AND start + 30 < '{today}' AND has(seen, start + 30))] AS did FROM {starts} {sets}")).await },
        async { ch.rows::<Now>(&format!("SELECT uniqExact(visitor) AS now FROM events WHERE {this} AND corrected > now() - INTERVAL 5 MINUTE")).await },
        // Without the place: one person is fewer than ten.
        async { ch.rows::<Recent>(&format!("SELECT app, name, platform, toUnixTimestamp64Milli(corrected) AS at FROM events WHERE {this} AND corrected BETWEEN now() - INTERVAL 1 DAY AND now() ORDER BY corrected DESC LIMIT 1 BY event_id LIMIT 4")).await },
    )?;

    let sum = |app: i32, platform: &str| {
        let find = |list: &[Total]| list.iter().find(|t| t.app == app && t.platform == platform).map_or((0.0, 0.0, 0.0), |t| (t.now, t.before, t.most));
        let (p, f, v, t) = (find(&people), find(&fresh), find(&visits), find(&spent));
        let back = back.iter().find(|b| b.app == app && b.platform == platform).map_or([None; 3], |b| [0, 1, 2].map(|i| (b.could[i] > 0).then(|| (100.0 * b.did[i] as f64 / b.could[i] as f64).round())));
        json!({ "people": p.0, "fresh": f.0, "visits": v.0, "time": t.0, "most_time": t.2, "back": back, "before": { "people": p.1, "fresh": f.1, "visits": v.1, "time": t.1 } })
    };
    let days: Vec<NaiveDate> = first.iter_days().take_while(|d| *d <= today).collect();
    let line = |app: i32, platform: &str| {
        let values = |list: &[OnDay]| days.iter().map(|d| list.iter().find(|x| x.app == app && x.platform == platform && x.day == *d).map_or(0.0, |x| x.value)).collect::<Vec<_>>();
        json!({ "people": values(&day_people), "fresh": values(&day_fresh), "visits": values(&day_visits), "time": values(&day_spent) })
    };
    let part = |app: i32, platform: &str| json!({ "app": app, "platform": platform, "sum": sum(app, platform), "days": line(app, platform) });
    let on: Vec<_> = ["web", "desktop", "android"].into_iter().filter(|p| people.iter().any(|t| t.platform == *p)).map(|p| part(0, p)).collect();
    let each: Vec<_> = apps.iter().map(|a| part(*a, "")).collect();
    Ok(Json(json!({ "days": days, "now": now.first().map_or(0, |n| n.now), "recent": recent, "all": part(0, ""),
        "apps": each, "platforms": on })))
}

pub async fn app(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let (days, only) = check(&range)?;
    let zone: String = sqlx::query_scalar("SELECT time_zone FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let (_, first, today) = period(&[zone], days);
    let ch = &admin.ch;
    let of_day = format!("app = {app} AND day BETWEEN '{first}' AND '{today}'{only}");
    let (people, platforms, actions, versions, countries) = tokio::try_join!(
        async { ch.rows::<People>(&format!("SELECT uniqExact(visitor) AS people FROM activity WHERE {of_day}")).await },
        async { ch.rows::<OnPlatform>(&format!("SELECT platform, uniqExact(visitor) AS people FROM activity WHERE {of_day} GROUP BY platform ORDER BY people DESC, platform")).await },
        async { ch.rows::<Action>(&format!("SELECT name, uniqExact(visitor) AS people, uniqExact(event_id) AS times FROM events WHERE {of_day} GROUP BY name ORDER BY people DESC, name LIMIT 50")).await },
        // The version somebody used last.
        async { ch.rows::<Version>(&format!("SELECT platform, version, count() AS people FROM (SELECT platform, visitor, argMax(version, corrected) AS version FROM events WHERE {of_day} GROUP BY platform, visitor) GROUP BY platform, version ORDER BY platform, people DESC, version LIMIT 100")).await },
        // The country somebody was in on most days, so each person counts once.
        async { ch.rows::<Country>(&format!("SELECT country, count() AS people FROM (SELECT visitor, argMax(country, (days, country)) AS country FROM (SELECT visitor, country, uniqExact(day) AS days FROM events WHERE {of_day} GROUP BY visitor, country) GROUP BY visitor) GROUP BY country ORDER BY people DESC, country")).await },
    )?;
    let (unknown, known): (Vec<_>, Vec<_>) = countries.into_iter().partition(|c| c.country.is_empty());
    let (named, small): (Vec<_>, Vec<_>) = known.into_iter().partition(|c| c.people >= SMALL);
    let total = |list: &[Country]| list.iter().map(|c| c.people).sum::<u64>();
    Ok(Json(json!({ "people": people.first().map_or(0, |p| p.people), "platforms": platforms, "actions": actions, "versions": versions, "countries": named, "small_countries": total(&small), "unknown_countries": total(&unknown) })))
}
