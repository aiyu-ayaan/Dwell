//! Controls: values that change an app without an update. The server applies the rules, apps get final values.
use chrono::{DateTime, Utc};
use dwell_contract::Platform;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool, types::Json};
use std::{cmp::Ordering, collections::HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Kind { Switch, Number, Text, Json }

/// Every condition that is given has to fit.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Empty: all.
    #[serde(default)]
    pub platforms: Vec<Platform>,
    /// This version or newer.
    #[serde(default)]
    pub from: Option<String>,
    /// Only versions before this one.
    #[serde(default)]
    pub below: Option<String>,
    /// Two letters each. Empty: all, also when the country is not known.
    #[serde(default)]
    pub countries: Vec<String>,
    /// "pt" is also for "pt-BR", but not the other way round.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Some of SYSTEMS.
    #[serde(default)]
    pub systems: Vec<String>,
    #[serde(default)]
    pub system_from: Option<String>,
    #[serde(default)]
    pub system_below: Option<String>,
    /// By the clock of the server, because a device can have a wrong one.
    #[serde(default)]
    pub starts: Option<DateTime<Utc>>,
    #[serde(default)]
    pub ends: Option<DateTime<Utc>>,
    #[serde(default)]
    pub details: Vec<Detail>,
    /// Share of the people for whom the rest fits, with up to 4 decimals.
    pub percent: f64,
    pub value: Value,
    /// Instead of `value`: nothing is sent, and the app uses the value built into it.
    #[serde(default)]
    pub built_in: bool,
}

pub const SYSTEMS: [&str; 6] = ["windows", "macos", "linux", "android", "ios", "chromeos"];

/// Something the app says about itself or the person, for example plan is "pro".
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    pub name: String,
    pub how: How,
    /// One of them is enough.
    pub values: Vec<String>,
}

/// From and Below compare numbers, or versions when the app sends text.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How { Is, Contains, From, Below }

/// What the team can change and undo.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize, FromRow)]
pub struct Setting {
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub unit: String,
    pub value: Value,
    #[serde(default)]
    #[sqlx(json)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub off: bool,
    /// Controls with the same word give their shares to the same people. Empty: this control picks its own.
    #[serde(default)]
    pub share_group: String,
    /// The same as in a rule, for everybody without a rule.
    #[serde(default)]
    pub built_in: bool,
}

#[derive(Clone, Serialize, FromRow)]
pub struct Control {
    #[sqlx(rename = "app_id")]
    pub app: i32,
    pub key: String,
    pub kind: Kind,
    /// Rises with each change, so two people cannot overwrite each other.
    pub version: i32,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub setting: Setting,
}

/// What is known about a device. An empty text means not known, and then no line that asks for it fits.
#[derive(Clone, Copy)]
pub struct Who<'a> { pub platform: Platform, pub version: &'a str, pub country: &'a str, pub language: &'a str, pub system: &'a str, pub system_version: &'a str, pub details: Option<&'a Map<String, Value>>, pub now: DateTime<Utc> }

impl<'a> Who<'a> {
    /// With what events tell about a device.
    pub fn seen(platform: Platform, version: &'a str, country: &'a str) -> Self { Self { platform, version, country, language: "", system: "", system_version: "", details: None, now: Utc::now() } }
}

impl Setting {
    pub fn value_for(&self, key: &str, who: &Who, install: uuid::Uuid) -> Option<Value> { self.value_at(who, place_in(self.picks_by(key), install)) }

    pub fn picks_by<'a>(&'a self, key: &'a str) -> &'a str { if self.share_group.is_empty() { key } else { &self.share_group } }

    /// None: the app uses the value built into it. `place` is where an install stands in the order of place_in().
    pub fn value_at(&self, who: &Who, place: u32) -> Option<Value> {
        if self.off { return Some(Value::Bool(false)) }
        let (value, built_in) = self.rules.iter().find(|r| r.fits(who, place)).map_or((&self.value, self.built_in), |r| (&r.value, r.built_in));
        (!built_in).then(|| value.clone())
    }
}

impl Rule {
    fn fits(&self, who: &Who, place: u32) -> bool {
        let between = |version: &str, from: &Option<String>, below: &Option<String>| {
            from.as_deref().is_none_or(|v| compare(version, v).is_some_and(Ordering::is_ge)) && below.as_deref().is_none_or(|v| compare(version, v).is_some_and(Ordering::is_lt))
        };
        (self.platforms.is_empty() || self.platforms.contains(&who.platform))
            && between(who.version, &self.from, &self.below)
            && (self.countries.is_empty() || self.countries.iter().any(|c| c == who.country))
            && (self.languages.is_empty() || self.languages.iter().any(|l| speaks(who.language, l)))
            && (self.systems.is_empty() || self.systems.iter().any(|s| s.eq_ignore_ascii_case(who.system)))
            && between(who.system_version, &self.system_from, &self.system_below)
            && self.starts.is_none_or(|t| who.now >= t)
            && self.ends.is_none_or(|t| who.now < t)
            && self.details.iter().all(|d| who.details.and_then(|all| all.get(&d.name)).is_some_and(|v| d.fits(v)))
            && place < self.places()
    }
}

impl Rule {
    /// How many of the 1,000,000 places the share has.
    pub fn places(&self) -> u32 { (self.percent * 10_000.0).round() as u32 }
}

impl Detail {
    fn fits(&self, sent: &Value) -> bool {
        let text = match sent { Value::String(s) => s.clone(), Value::Bool(b) => b.to_string(), Value::Number(n) => n.to_string(), _ => return false };
        let order = |v: &str| match sent { Value::Number(n) => n.as_f64()?.partial_cmp(&v.parse().ok()?), _ => compare(&text, v) };
        self.values.iter().any(|v| match self.how {
            How::Is => *v == text || sent.is_number() && order(v) == Some(Ordering::Equal),
            How::Contains => text.contains(v.as_str()),
            How::From => order(v).is_some_and(Ordering::is_ge),
            How::Below => order(v).is_some_and(Ordering::is_lt),
        })
    }
}

/// Android writes pt_BR, browsers pt-BR.
fn speaks(device: &str, wanted: &str) -> bool {
    let (device, wanted) = (device.replace('_', "-").to_lowercase(), wanted.to_lowercase());
    device.strip_prefix(&wanted).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

/// 0 to 999,999, always the same for an install and a control. So a higher percentage only adds people and takes nobody out.
/// The last two digits of the number are the whole percent, as they were before shares had decimals. So nobody moved.
fn place_in(key: &str, install: uuid::Uuid) -> u32 {
    let hash = Sha256::new().chain_update(install.as_bytes()).chain_update(key).finalize();
    let n = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]);
    n % 100 * 10_000 + n / 100 % 10_000
}

/// By numbers: 2.10 is newer than 2.9, and 2.0 is the same as 2. What follows "-" or "+" does not count.
/// None for a version without numbers, like "dev". It is neither old nor new, so no line about versions fits it.
fn compare(a: &str, b: &str) -> Option<Ordering> {
    let parts = |v: &str| v.trim_start_matches('v').split(['-', '+']).next()?.split('.').map(|p| p.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    let (a, b) = (parts(a)?, parts(b)?);
    Some((0..a.len().max(b.len())).map(|i| a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal))
}

impl Setting {
    /// The reason is shown to the person who wrote it.
    pub fn check(&self, kind: Kind, platforms: &[String]) -> Result<(), &'static str> {
        let fits = |v: &Value| match kind { Kind::Switch => v.is_boolean(), Kind::Number => v.is_number(), Kind::Text => v.is_string(), Kind::Json => true };
        let numbers = |v: &str| v.len() <= 50 && v.split('.').all(|p| !p.is_empty() && p.len() < 10 && p.bytes().all(|b| b.is_ascii_digit()));
        let version = |v: &Option<String>| v.as_deref().is_none_or(numbers);
        let language = |l: &String| l.len() <= 35 && l.split('-').enumerate().all(|(i, p)| (if i == 0 { 2..=3 } else { 1..=8 }).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()));
        if self.name.trim().is_empty() || self.name.chars().count() > 100 { return Err("The control needs a name of up to 100 characters") }
        if self.about.chars().count() > 300 || self.unit.chars().count() > 20 { return Err("The description can have 300 characters and the unit 20") }
        if self.share_group.chars().count() > 60 { return Err("The word for the same people can have 60 characters") }
        if self.off && kind != Kind::Switch { return Err("Only an on or off control can be switched off for everyone") }
        if self.rules.len() > 50 { return Err("A control can have up to 50 rules") }
        if serde_json::to_string(self).map_or(true, |s| s.len() > 64 * 1024 || s.contains("\\u0000")) { return Err("This is too long, or it has characters that cannot be saved") }
        if !fits(&self.value) || !self.rules.iter().all(|r| fits(&r.value)) { return Err("A value does not fit this kind of control") }
        for r in &self.rules {
            if !(0.0..=100.0).contains(&r.percent) { return Err("A share is between 0 and 100 percent") }
            if (r.percent * 10_000.0 - f64::from(r.places())).abs() > 1e-6 { return Err("A share can have up to 4 decimals") }
            if !r.platforms.iter().all(|p| platforms.iter().any(|q| q == p.name())) { return Err("The app does not run on one of these devices") }
            if !version(&r.from) || !version(&r.below) { return Err("Write a version with numbers and dots, for example 2.4.0") }
            // Web 5.1 and Android 2.3 have nothing to do with each other.
            if (r.from.is_some() || r.below.is_some()) && r.platforms.len() != 1 && platforms.len() != 1 { return Err("A rule with a version needs exactly one kind of device") }
            if !r.countries.iter().all(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase())) { return Err("Write countries with two letters, for example DE") }
            if !r.languages.iter().all(language) { return Err("Write languages with two letters, for example de or pt-BR") }
            if !r.systems.iter().all(|s| SYSTEMS.contains(&s.as_str())) { return Err("Dwell does not know one of these systems") }
            if !version(&r.system_from) || !version(&r.system_below) { return Err("Write the version of a system with numbers and dots, for example 10.0") }
            // Windows 11 and Android 15 have nothing to do with each other.
            if (r.system_from.is_some() || r.system_below.is_some()) && r.systems.len() != 1 { return Err("A line with the version of a system needs exactly one system") }
            if r.starts.zip(r.ends).is_some_and(|(a, b)| a >= b) { return Err("The end has to be after the start") }
            if r.details.len() > 20 { return Err("A line can ask for up to 20 details") }
            for d in &r.details {
                if d.name.is_empty() || d.name.chars().count() > 100 { return Err("A detail needs the name that the app sends, up to 100 characters") }
                if d.values.is_empty() || d.values.len() > 100 || d.values.iter().any(|v| v.is_empty() || v.chars().count() > 500) { return Err("A detail needs 1 to 100 values of up to 500 characters") }
                if matches!(d.how, How::From | How::Below) && !(d.values.len() == 1 && (numbers(&d.values[0]) || d.values[0].parse().is_ok_and(f64::is_finite))) { return Err("At least and less than need one number or version") }
            }
        }
        Ok(())
    }
}

/// The controls of these apps, or of all, or those that were deleted. One that cannot be read, for example after going back to an older Dwell, is left out:
/// apps then use the value built into them. It must not stop the others.
pub async fn read(db: impl PgExecutor<'_>, apps: Option<&[i32]>, deleted: bool) -> sqlx::Result<Vec<Control>> {
    let rows = sqlx::query("SELECT app_id, key, kind, version, name, about, unit, value, rules, off, share_group, built_in FROM control WHERE ($1::int[] IS NULL OR app_id = ANY($1)) AND (removed_at IS NOT NULL) = $2 ORDER BY lower(name), app_id").bind(apps).bind(deleted).fetch_all(db).await?;
    Ok(rows.iter().filter_map(|r| Control::from_row(r).inspect_err(|e| eprintln!("a control cannot be read: {e}")).ok()).collect())
}

/// False if the app already has one with this key. A deleted one is replaced, and its history goes on unless it was another kind.
pub async fn insert(db: &mut PgConnection, app: i32, key: &str, kind: Kind, s: &Setting) -> sqlx::Result<bool> {
    sqlx::query("DELETE FROM control_change h USING control c WHERE c.app_id = $1 AND c.key = $2 AND c.kind <> $3 AND c.removed_at IS NOT NULL AND h.app_id = c.app_id AND h.key = c.key").bind(app).bind(key).bind(kind).execute(&mut *db).await?;
    let made = sqlx::query("INSERT INTO control (app_id, key, kind, name, value, rules, off, about, unit, share_group, built_in) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        ON CONFLICT (app_id, key) DO UPDATE SET (kind, name, value, rules, off, about, unit, share_group, built_in, version, removed_at) =
            (excluded.kind, excluded.name, excluded.value, excluded.rules, excluded.off, excluded.about, excluded.unit, excluded.share_group, excluded.built_in, control.version + 1, NULL) WHERE control.removed_at IS NOT NULL")
        .bind(app).bind(key).bind(kind).bind(&s.name).bind(&s.value).bind(Json(&s.rules)).bind(s.off).bind(&s.about).bind(&s.unit).bind(&s.share_group).bind(s.built_in).execute(db).await?;
    Ok(made.rows_affected() > 0)
}

/// Of every app. The intake keeps them in memory, so it answers while PostgreSQL is down.
pub async fn load(pg: &PgPool) -> anyhow::Result<HashMap<i32, Vec<Control>>> {
    let mut apps = HashMap::<i32, Vec<Control>>::new();
    for c in read(pg, None, false).await? { apps.entry(c.app).or_default().push(c) }
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn control(rules: Value) -> Setting { Setting { name: "PDF".into(), value: json!(false), rules: serde_json::from_value(rules).unwrap(), ..Default::default() } }
    fn who(platform: Platform, version: &'static str, country: &'static str) -> Who<'static> { Who::seen(platform, version, country) }

    #[test]
    fn the_first_rule_that_fits_decides() {
        let mut c = control(json!([
            { "platforms": ["android"], "below": "2.4.0", "percent": 100, "value": false },
            { "platforms": ["android", "desktop"], "percent": 100, "value": true },
            { "countries": ["DE"], "percent": 100, "value": true }]));
        for (platform, version, country, value) in [(Platform::Android, "2.3.9", "DE", false), (Platform::Android, "2.4", "", true), (Platform::Android, "2.10.0-beta", "", true), (Platform::Web, "9", "FR", false), (Platform::Web, "9", "", false), (Platform::Web, "9", "DE", true)] {
            assert_eq!(c.value_for("pdf_export", &who(platform, version, country), Uuid::nil()), Some(json!(value)), "{platform:?} {version} {country}");
        }
        for version in ["", "dev", "2.x", "99999999999999999999"] { assert_eq!(control(json!([{ "below": "9", "percent": 100, "value": true }])).value_for("pdf_export", &who(Platform::Web, version, ""), Uuid::nil()), Some(json!(false)), "{version}"); }
        c.off = true;
        assert_eq!(c.value_for("pdf_export", &who(Platform::Desktop, "1", ""), Uuid::nil()), Some(json!(false)));
    }

    #[test]
    fn a_line_asks_for_language_system_details_and_time() {
        let details = json!({ "plan": "pro", "seats": 5, "beta": true, "engine": "2.10", "gone": null, "list": ["pro"] });
        let start: DateTime<Utc> = "2027-01-01T00:00:00Z".parse().unwrap();
        let at = |rule: Value, now| {
            let mut rule = rule; rule["percent"] = json!(100); rule["value"] = json!(true);
            let c = control(json!([rule]));
            assert_eq!(c.check(Kind::Switch, &["web".into()]), Ok(()), "{rule}");
            c.value_at(&Who { language: "pt_BR", system: "Windows", system_version: "10.0.22631", details: details.as_object(), now, ..who(Platform::Web, "1", "") }, 0) == Some(json!(true))
        };
        let fits = |rule: Value| at(rule, start);
        let detail = |name: &str, how: &str, values: Value| json!({ "details": [{ "name": name, "how": how, "values": values }] });
        for yes in [json!({ "languages": ["de", "pt"] }), json!({ "languages": ["pt-br"] }), json!({ "systems": ["windows"], "system_from": "10.0.22000", "system_below": "11" }),
            detail("plan", "is", json!(["free", "pro"])), detail("plan", "contains", json!(["r"])), detail("seats", "is", json!(["5.0"])), detail("seats", "from", json!(["5"])), detail("seats", "below", json!(["5.5"])),
            detail("beta", "is", json!(["true"])), detail("engine", "from", json!(["2.9"]))] { assert!(fits(yes.clone()), "{yes}"); }
        for no in [json!({ "languages": ["pt-PT"] }), json!({ "languages": ["pt-BR-x"] }), json!({ "systems": ["linux"] }), json!({ "systems": ["windows"], "system_from": "11" }),
            detail("plan", "is", json!(["Pro"])), detail("seats", "below", json!(["5"])), detail("plan", "from", json!(["1"])), detail("gone", "is", json!(["null"])), detail("list", "contains", json!(["pro"])), detail("missing", "below", json!(["9"])),
            json!({ "details": [{ "name": "plan", "how": "is", "values": ["pro"] }, { "name": "seats", "how": "is", "values": ["6"] }] })] { assert!(!fits(no.clone()), "{no}"); }
        let week = json!({ "starts": "2027-01-01T00:00:00Z", "ends": "2027-01-08T01:00:00+01:00" });
        let second = chrono::Duration::seconds(1);
        for (now, on) in [(start - second, false), (start, true), (start + chrono::Duration::days(7) - second, true), (start + chrono::Duration::days(7), false)] { assert_eq!(at(week.clone(), now), on, "{now}"); }
        // A device that says nothing about itself: no line about it fits, also not "less than".
        for rule in [json!({ "languages": ["de"] }), json!({ "systems": ["windows"], "system_below": "99" }), detail("seats", "below", json!(["9"]))] {
            let mut rule = rule; rule["percent"] = json!(100); rule["value"] = json!(true);
            assert_eq!(control(json!([rule])).value_at(&who(Platform::Web, "1", ""), 0), Some(json!(false)));
        }
    }

    #[test]
    fn a_line_can_leave_the_value_to_the_app() {
        let mut c = control(json!([{ "platforms": ["web"], "percent": 100, "value": true, "built_in": true }]));
        let get = |c: &Setting, p| c.value_at(&who(p, "1", ""), 0);
        assert_eq!((get(&c, Platform::Web), get(&c, Platform::Desktop)), (None, Some(json!(false))));
        c.built_in = true;
        assert_eq!(get(&c, Platform::Desktop), None);
        c.off = true;
        assert_eq!(get(&c, Platform::Web), Some(json!(false)), "off for everyone wins");
    }

    #[test]
    fn a_higher_share_only_adds_people() {
        let people: Vec<Uuid> = (0..10_000).map(|_| Uuid::new_v4()).collect();
        let on = |percent: f64| people.iter().filter(|p| control(json!([{ "percent": percent, "value": true }])).value_for("pdf_export", &who(Platform::Web, "1", ""), **p) == Some(json!(true))).collect::<Vec<_>>();
        let (none, some, more, every) = (on(0.0), on(20.0), on(50.0), on(100.0));
        assert!(none.is_empty() && every.len() == people.len() && some.iter().all(|p| more.contains(p)));
        assert!((1_700..2_300).contains(&some.len()) && (4_600..5_400).contains(&more.len()), "{} {}", some.len(), more.len());
        let (tiny, half) = (on(0.5), on(20.5));
        assert!((20..90).contains(&tiny.len()) && some.iter().all(|p| half.contains(p)) && half.len() > some.len(), "{} {}", tiny.len(), half.len());
        // Whole percents pick the same people as before decimals were possible.
        assert!(people.iter().all(|p| { let h = Sha256::new().chain_update(p.as_bytes()).chain_update("a").finalize(); place_in("a", *p) / 10_000 == u32::from_be_bytes([h[0], h[1], h[2], h[3]]) % 100 }));
    }

    #[test]
    fn controls_with_the_same_word_pick_the_same_people() {
        let (own, shared) = (control(json!([{ "percent": 30, "value": true }])), Setting { share_group: "new_look".into(), ..control(json!([{ "percent": 30, "value": true }])) });
        let people: Vec<Uuid> = (0..1000).map(|_| Uuid::new_v4()).collect();
        let who = who(Platform::Web, "1", "");
        let get = |s: &Setting, key: &str| people.iter().map(|p| s.value_for(key, &who, *p)).collect::<Vec<_>>();
        assert_eq!(get(&shared, "a"), get(&shared, "b"));
        assert_ne!(get(&own, "a"), get(&own, "b"));
    }

    #[test]
    fn wrong_settings_are_refused() {
        let both = ["web".to_owned(), "android".to_owned()];
        let check = |kind, value: Value, rule: Value| { let rules = if rule.is_null() { json!([]) } else { json!([rule]) }; Setting { name: "A".into(), value, rules: serde_json::from_value(rules).unwrap(), ..Default::default() }.check(kind, &both) };
        assert!(check(Kind::Switch, json!(true), json!({ "platforms": ["web"], "from": "2.0", "percent": 5, "value": false })).is_ok());
        for (kind, value, rule) in [
            (Kind::Switch, json!("yes"), Value::Null), (Kind::Number, json!("5"), Value::Null), (Kind::Text, json!("a\0"), Value::Null), (Kind::Number, json!(5), json!({ "percent": 5, "value": "6" })),
            (Kind::Switch, json!(true), json!({ "percent": 101, "value": true })), (Kind::Switch, json!(true), json!({ "percent": -1, "value": true })), (Kind::Switch, json!(true), json!({ "percent": 0.00001, "value": true })), (Kind::Switch, json!(true), json!({ "platforms": ["desktop"], "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "from": "2.0", "percent": 1, "value": true })), (Kind::Switch, json!(true), json!({ "platforms": ["web"], "from": "two", "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "countries": ["de"], "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "languages": ["german"], "percent": 1, "value": true })), (Kind::Switch, json!(true), json!({ "systems": ["beos"], "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "systems": ["windows", "linux"], "system_from": "10", "percent": 1, "value": true })), (Kind::Switch, json!(true), json!({ "starts": "2027-01-02T00:00:00Z", "ends": "2027-01-01T00:00:00Z", "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "details": [{ "name": "", "how": "is", "values": ["a"] }], "percent": 1, "value": true })), (Kind::Switch, json!(true), json!({ "details": [{ "name": "a", "how": "is", "values": [] }], "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "details": [{ "name": "a", "how": "from", "values": ["NaN"] }], "percent": 1, "value": true }))] { assert!(check(kind, value.clone(), rule.clone()).is_err(), "{value} {rule}"); }
    }
}
