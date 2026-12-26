//! Checks events and turns them into rows for ClickHouse.
use crate::{apps::AppInfo, location::place::Place};
use chrono::{DateTime, TimeDelta, Utc};
use dwell_contract::{Batch, Event};
use serde::Serialize;
use uuid::Uuid;

const OLDEST: TimeDelta = TimeDelta::days(90);
pub const LATEST_CLOCK: i64 = 4_102_444_800_000; // the year 2100

#[derive(Serialize)]
struct Row<'a> {
    app: i32, name: &'a str, ts: String, corrected: String, day: String, event_id: Uuid,
    install: Uuid, visitor: Uuid, session: Uuid, platform: dwell_contract::Platform, version: &'a str,
    country: &'a str, region: &'a str, city: &'a str, props: String,
}

/// Returns one line of JSON for each good event, and the IDs of the others.
pub fn rows(batch: &Batch, app: &AppInfo, place: &Place, now: DateTime<Utc>) -> (Vec<String>, Vec<Uuid>) {
    let (mut lines, mut refused) = (Vec::new(), Vec::new());
    for event in &batch.events {
        match row(event, batch, app, place, now) {
            Some(row) => lines.push(serde_json::to_string(&row).expect("a row is always valid JSON")),
            None => refused.push(event.event_id),
        }
    }
    (lines, refused)
}

fn row<'a>(event: &'a Event, batch: &Batch, app: &AppInfo, place: &'a Place, now: DateTime<Utc>) -> Option<Row<'a>> {
    let props = serde_json::to_string(&event.props).ok()?;
    let good = !event.name.trim().is_empty() && event.name.chars().count() <= 100 && event.version.chars().count() <= 50
        && props.len() <= 8 * 1024 && (0..LATEST_CLOCK).contains(&event.ts) && (0..LATEST_CLOCK).contains(&batch.sent_at);
    if !good { return None }
    let ts = DateTime::from_timestamp_millis(event.ts)?;
    // The age of the event on the device's clock is right even when the clock itself is wrong.
    let corrected = (now - TimeDelta::milliseconds(batch.sent_at - event.ts)).min(now);
    if now - corrected > OLDEST { return None }
    let text = |t: DateTime<Utc>| t.format("%Y-%m-%d %H:%M:%S%.3f").to_string();
    let word = |w: &'a Option<String>| w.as_deref().unwrap_or("");
    // The visit is all that is known then. It ends, and the next one is somebody new.
    let (install, visitor) = if app.anonymous { (event.session, event.session) } else { (batch.install, event.visitor) };
    Some(Row {
        app: app.id, name: &event.name, ts: text(ts), corrected: text(corrected),
        day: corrected.with_timezone(&app.time_zone).date_naive().to_string(), event_id: event.event_id,
        install, visitor, session: event.session, platform: batch.platform, version: &event.version,
        country: word(&place.country), region: word(&place.region), city: word(&place.city), props,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location::place::Detail;
    use dwell_contract::Platform;

    const DAY: i64 = 86_400_000;
    const NOW: i64 = 1_766_300_000_000; // 2025-12-21 06:53:20 UTC

    fn event(ts: i64) -> Event {
        Event { event_id: Uuid::new_v4(), ts, visitor: Uuid::nil(), session: Uuid::nil(), name: "open".into(), version: "1".into(), props: Default::default() }
    }
    fn check(sent_at: i64, events: Vec<Event>, zone: chrono_tz::Tz) -> (Vec<serde_json::Value>, usize) {
        let batch = Batch { batch: Uuid::nil(), sent_at, install: Uuid::nil(), platform: Platform::Web, events };
        let app = AppInfo { id: 1, time_zone: zone, detail: Detail::City, sign_in_key: None, login: None, anonymous: false, platforms: vec![], only_builds: None };
        let (lines, refused) = rows(&batch, &app, &Place::default(), DateTime::from_timestamp_millis(NOW).unwrap());
        (lines.iter().map(|l| serde_json::from_str(l).unwrap()).collect(), refused.len())
    }

    #[test]
    fn a_wrong_clock_is_corrected_and_the_original_time_is_kept() {
        // The device is one year behind. The event is 10 seconds old.
        let (rows, _) = check(NOW - 365 * DAY, vec![event(NOW - 365 * DAY - 10_000)], chrono_tz::UTC);
        assert_eq!(rows[0]["ts"], "2024-12-21 06:53:10.000");
        assert_eq!(rows[0]["corrected"], "2025-12-21 06:53:10.000");
    }

    #[test]
    fn an_anonymous_app_saves_no_id_that_lasts_longer_than_a_visit() {
        let (install, visit) = (Uuid::new_v4(), Uuid::new_v4());
        let event = Event { visitor: Uuid::new_v4(), session: visit, ..event(NOW) };
        let app = AppInfo { id: 1, time_zone: chrono_tz::UTC, detail: Detail::City, sign_in_key: None, login: None, anonymous: true, platforms: vec![], only_builds: None };
        let (lines, _) = rows(&Batch { batch: Uuid::nil(), sent_at: NOW, install, platform: Platform::Web, events: vec![event.clone()] }, &app, &Place::default(), DateTime::from_timestamp_millis(NOW).unwrap());
        assert!(lines[0].contains(&visit.to_string()) && !lines[0].contains(&install.to_string()) && !lines[0].contains(&event.visitor.to_string()));
    }

    #[test]
    fn the_day_follows_the_apps_time_zone() {
        for (zone, day) in [(chrono_tz::UTC, "2025-12-21"), (chrono_tz::America::Los_Angeles, "2025-12-20")] {
            assert_eq!(check(NOW, vec![event(NOW)], zone).0[0]["day"], day);
        }
    }

    #[test]
    fn an_event_from_the_future_happens_now() {
        assert_eq!(check(NOW, vec![event(NOW + DAY)], chrono_tz::UTC).0[0]["corrected"], "2025-12-21 06:53:20.000");
    }

    #[test]
    fn only_bad_events_are_refused() {
        let mut bad = vec![event(NOW - 91 * DAY), event(-1), event(i64::MAX), event(NOW), event(NOW), event(NOW)];
        bad[3].name = " ".into();
        bad[4].name = "x".repeat(101);
        bad[5].props.insert("text".into(), "x".repeat(9000).into());
        let n = bad.len();
        bad.push(event(NOW - 89 * DAY));
        let (rows, refused) = check(NOW, bad, chrono_tz::UTC);
        assert_eq!((rows.len(), refused), (1, n));
        assert_eq!(check(i64::MIN, vec![event(NOW)], chrono_tz::UTC).1, 1);
    }
}
