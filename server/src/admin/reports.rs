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
pub struct Range { days: Option<u64>, platform: Option<Platform> }

#[derive(Deserialize)] struct Sums { people: u64, before: u64, fresh: u64 }
#[derive(Deserialize)] struct Visits { visits: u64, now: u64 }
#[derive(Deserialize)] struct DayPeople { day: NaiveDate, people: u64 }
#[derive(Deserialize)] struct DayVisits { day: NaiveDate, visits: u64 }
#[derive(Serialize, Deserialize)] struct OnPlatform { platform: String, people: u64 }
#[derive(Serialize, Deserialize)] struct Action { name: String, people: u64, times: u64 }
#[derive(Serialize, Deserialize)] struct Version { platform: String, version: String, people: u64 }
#[derive(Serialize, Deserialize)] struct Country { country: String, people: u64 }

/// Days follow the app's time zone. The last one is today and not over yet.
async fn period(admin: &Admin, app: i32, days: u64) -> Result<(NaiveDate, NaiveDate, NaiveDate), Error> {
    let zone: String = sqlx::query_scalar("SELECT time_zone FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let today = Utc::now().with_timezone(&zone.parse().unwrap_or(chrono_tz::UTC)).date_naive();
    let first = today - Days::new(days - 1);
    Ok((first - Days::new(days), first, today))
}

fn check(range: &Range) -> Result<(u64, String), Error> {
    let days = range.days.unwrap_or(30);
    if ![7, 30, 90].contains(&days) { return Err(Error::Bad("Choose 7, 30 or 90 days")) }
    Ok((days, range.platform.map_or(String::new(), |p| format!(" AND platform = '{}'", p.name()))))
}

async fn sums(admin: &Admin, app: i32, before: NaiveDate, first: NaiveDate, today: NaiveDate, only: &str) -> Result<Sums, Error> {
    // One row for each person: the first day ever, and whether they came in each period.
    let sql = format!("SELECT countIf(here) AS people, countIf(earlier) AS before, countIf(start >= '{first}') AS fresh FROM (
        SELECT visitor, min(day) AS start, countIf(day >= '{first}') > 0 AS here, countIf(day >= '{before}' AND day < '{first}') > 0 AS earlier FROM activity WHERE app = {app} AND day <= '{today}'{only} GROUP BY visitor)");
    Ok(admin.ch.rows(&sql).await?.pop().unwrap_or(Sums { people: 0, before: 0, fresh: 0 }))
}

/// Each app on its own. Adding them up would count people twice.
pub async fn overview(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    let (days, only) = check(&range)?;
    let apps: Vec<i32> = sqlx::query_scalar("SELECT id FROM app ORDER BY id").fetch_all(&admin.pg).await?;
    let mut out = vec![];
    for app in apps.into_iter().filter(|a| member.role_in(*a).is_some()) {
        let (before, first, today) = period(&admin, app, days).await?;
        let s = sums(&admin, app, before, first, today, &only).await?;
        out.push(json!({ "app": app, "people": s.people, "before": s.before, "fresh": s.fresh }));
    }
    Ok(Json(out.into()))
}

pub async fn app(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Query(range): Query<Range>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let (days, only) = check(&range)?;
    let (before, first, today) = period(&admin, app, days).await?;
    let ch = &admin.ch;
    let of_day = format!("app = {app} AND day BETWEEN '{first}' AND '{today}'{only}");
    // Events are sorted by the device's own time, which can be wrong. No event is older than 90 days when it arrives, so ts alone is not enough.
    // shortcut: this reads all events of the app, add a daily table for visits and actions when reports take longer than a second
    let (sums, visits, people, daily, platforms, actions, versions, countries) = tokio::try_join!(
        sums(&admin, app, before, first, today, &only),
        async { Ok(ch.rows::<Visits>(&format!("SELECT uniqExact(session) AS visits, uniqExactIf(visitor, corrected > now() - INTERVAL 5 MINUTE) AS now FROM events WHERE {of_day}")).await?) },
        async { Ok(ch.rows::<DayPeople>(&format!("SELECT day, uniqExact(visitor) AS people FROM activity WHERE {of_day} GROUP BY day")).await?) },
        async { Ok(ch.rows::<DayVisits>(&format!("SELECT day, uniqExact(session) AS visits FROM events WHERE {of_day} GROUP BY day")).await?) },
        async { Ok(ch.rows::<OnPlatform>(&format!("SELECT platform, uniqExact(visitor) AS people FROM activity WHERE {of_day} GROUP BY platform ORDER BY people DESC, platform")).await?) },
        async { Ok(ch.rows::<Action>(&format!("SELECT name, uniqExact(visitor) AS people, uniqExact(event_id) AS times FROM events WHERE {of_day} GROUP BY name ORDER BY people DESC, name LIMIT 50")).await?) },
        // The version somebody used last.
        async { Ok(ch.rows::<Version>(&format!("SELECT platform, version, count() AS people FROM (SELECT platform, visitor, argMax(version, corrected) AS version FROM events WHERE {of_day} GROUP BY platform, visitor) GROUP BY platform, version ORDER BY platform, people DESC, version LIMIT 100")).await?) },
        // The country somebody was in on most days, so each person counts once.
        async { Ok(ch.rows::<Country>(&format!("SELECT country, count() AS people FROM (SELECT visitor, argMax(country, (days, country)) AS country FROM (SELECT visitor, country, uniqExact(day) AS days FROM events WHERE {of_day} GROUP BY visitor, country) GROUP BY visitor) GROUP BY country ORDER BY people DESC, country")).await?) },
    )?;
    let days: Vec<_> = first.iter_days().take_while(|d| *d <= today).map(|day| json!({ "day": day,
        "people": people.iter().find(|p| p.day == day).map_or(0, |p| p.people), "visits": daily.iter().find(|p| p.day == day).map_or(0, |p| p.visits) })).collect();
    let (unknown, known): (Vec<_>, Vec<_>) = countries.into_iter().partition(|c| c.country.is_empty());
    let (named, small): (Vec<_>, Vec<_>) = known.into_iter().partition(|c| c.people >= SMALL);
    let total = |list: &[Country]| list.iter().map(|c| c.people).sum::<u64>();
    let v = visits.first();
    Ok(Json(json!({ "people": sums.people, "before": sums.before, "fresh": sums.fresh, "visits": v.map_or(0, |v| v.visits), "now": v.map_or(0, |v| v.now),
        "days": days, "platforms": platforms, "actions": actions, "versions": versions, "countries": named, "small_countries": total(&small), "unknown_countries": total(&unknown) })))
}
