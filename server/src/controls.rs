//! Controls: values that change an app without an update. The server applies the rules, apps get final values.
use dwell_contract::Platform;
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
    /// Share of the people for whom the rest fits.
    pub percent: u8,
    pub value: Value,
}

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
}

#[derive(Serialize, FromRow)]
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

pub struct Who<'a> { pub platform: Platform, pub version: &'a str, pub country: &'a str, pub install: uuid::Uuid }

impl Setting {
    pub fn value_for(&self, key: &str, who: &Who) -> Value { self.value_at(who.platform, who.version, who.country, place_in(key, who.install)) }

    /// `place` is where an install stands in the order of place_in().
    pub fn value_at(&self, platform: Platform, version: &str, country: &str, place: u8) -> Value {
        if self.off { return Value::Bool(false) }
        self.rules.iter().find(|r| r.fits(platform, version, country, place)).map_or(&self.value, |r| &r.value).clone()
    }
}

impl Rule {
    fn fits(&self, platform: Platform, version: &str, country: &str, place: u8) -> bool {
        (self.platforms.is_empty() || self.platforms.contains(&platform))
            && self.from.as_deref().is_none_or(|v| compare(version, v).is_some_and(Ordering::is_ge))
            && self.below.as_deref().is_none_or(|v| compare(version, v).is_some_and(Ordering::is_lt))
            && (self.countries.is_empty() || self.countries.iter().any(|c| c == country))
            && place < self.percent
    }
}

/// 0 to 99, always the same for an install and a control. So a higher percentage only adds people and takes nobody out.
fn place_in(key: &str, install: uuid::Uuid) -> u8 {
    let hash = Sha256::new().chain_update(install.as_bytes()).chain_update(key).finalize();
    (u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 100) as u8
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
        let version = |v: &Option<String>| v.as_ref().is_none_or(|v| v.len() <= 50 && !v.is_empty() && v.split('.').all(|p| !p.is_empty() && p.len() < 10 && p.bytes().all(|b| b.is_ascii_digit())));
        if self.name.trim().is_empty() || self.name.chars().count() > 100 { return Err("The control needs a name of up to 100 characters") }
        if self.about.chars().count() > 300 || self.unit.chars().count() > 20 { return Err("The description can have 300 characters and the unit 20") }
        if self.off && kind != Kind::Switch { return Err("Only an on or off control can be switched off for everyone") }
        if self.rules.len() > 50 { return Err("A control can have up to 50 rules") }
        if serde_json::to_string(self).map_or(true, |s| s.len() > 64 * 1024 || s.contains("\\u0000")) { return Err("This is too long, or it has characters that cannot be saved") }
        if !fits(&self.value) || !self.rules.iter().all(|r| fits(&r.value)) { return Err("A value does not fit this kind of control") }
        for r in &self.rules {
            if r.percent > 100 { return Err("A share is between 0 and 100 percent") }
            if !r.platforms.iter().all(|p| platforms.iter().any(|q| q == p.name())) { return Err("The app does not run on one of these devices") }
            if !version(&r.from) || !version(&r.below) { return Err("Write a version with numbers and dots, for example 2.4.0") }
            // Web 5.1 and Android 2.3 have nothing to do with each other.
            if (r.from.is_some() || r.below.is_some()) && r.platforms.len() != 1 && platforms.len() != 1 { return Err("A rule with a version needs exactly one kind of device") }
            if !r.countries.iter().all(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase())) { return Err("Write countries with two letters, for example DE") }
        }
        Ok(())
    }
}

/// The controls of these apps, or of all. One that cannot be read, for example after going back to an older Dwell, is left out:
/// apps then use the value built into them. It must not stop the others.
pub async fn read(db: impl PgExecutor<'_>, apps: Option<&[i32]>) -> sqlx::Result<Vec<Control>> {
    let rows = sqlx::query("SELECT app_id, key, kind, version, name, about, unit, value, rules, off FROM control WHERE $1::int[] IS NULL OR app_id = ANY($1) ORDER BY lower(name), app_id").bind(apps).fetch_all(db).await?;
    Ok(rows.iter().filter_map(|r| Control::from_row(r).inspect_err(|e| eprintln!("a control cannot be read: {e}")).ok()).collect())
}

/// False if the app already has one with this key.
pub async fn insert(db: &mut PgConnection, app: i32, key: &str, kind: Kind, s: &Setting) -> sqlx::Result<bool> {
    let made = sqlx::query("INSERT INTO control (app_id, key, kind, name, value, rules, off, about, unit) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT DO NOTHING")
        .bind(app).bind(key).bind(kind).bind(&s.name).bind(&s.value).bind(Json(&s.rules)).bind(s.off).bind(&s.about).bind(&s.unit).execute(db).await?;
    Ok(made.rows_affected() > 0)
}

/// Of every app. The intake keeps them in memory, so it answers while PostgreSQL is down.
pub async fn load(pg: &PgPool) -> anyhow::Result<HashMap<i32, Vec<Control>>> {
    let mut apps = HashMap::<i32, Vec<Control>>::new();
    for c in read(pg, None).await? { apps.entry(c.app).or_default().push(c) }
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn control(rules: Value) -> Setting { Setting { name: "PDF".into(), value: json!(false), rules: serde_json::from_value(rules).unwrap(), ..Default::default() } }
    fn who(platform: Platform, version: &'static str, country: &'static str) -> Who<'static> { Who { platform, version, country, install: Uuid::nil() } }

    #[test]
    fn the_first_rule_that_fits_decides() {
        let mut c = control(json!([
            { "platforms": ["android"], "below": "2.4.0", "percent": 100, "value": false },
            { "platforms": ["android", "desktop"], "percent": 100, "value": true },
            { "countries": ["DE"], "percent": 100, "value": true }]));
        for (platform, version, country, value) in [(Platform::Android, "2.3.9", "DE", false), (Platform::Android, "2.4", "", true), (Platform::Android, "2.10.0-beta", "", true), (Platform::Web, "9", "FR", false), (Platform::Web, "9", "", false), (Platform::Web, "9", "DE", true)] {
            assert_eq!(c.value_for("pdf_export", &who(platform, version, country)), json!(value), "{platform:?} {version} {country}");
        }
        for version in ["", "dev", "2.x", "99999999999999999999"] { assert_eq!(control(json!([{ "below": "9", "percent": 100, "value": true }])).value_for("pdf_export", &who(Platform::Web, version, "")), json!(false), "{version}"); }
        c.off = true;
        assert_eq!(c.value_for("pdf_export", &who(Platform::Desktop, "1", "")), json!(false));
    }

    #[test]
    fn a_higher_share_only_adds_people() {
        let people: Vec<Uuid> = (0..10_000).map(|_| Uuid::new_v4()).collect();
        let on = |percent: u8| people.iter().filter(|p| control(json!([{ "percent": percent, "value": true }])).value_for("pdf_export", &Who { install: **p, ..who(Platform::Web, "1", "") }) == json!(true)).collect::<Vec<_>>();
        let (none, some, more, every) = (on(0), on(20), on(50), on(100));
        assert!(none.is_empty() && every.len() == people.len() && some.iter().all(|p| more.contains(p)));
        assert!((1_700..2_300).contains(&some.len()) && (4_600..5_400).contains(&more.len()), "{} {}", some.len(), more.len());
    }

    #[test]
    fn wrong_settings_are_refused() {
        let both = ["web".to_owned(), "android".to_owned()];
        let check = |kind, value: Value, rule: Value| { let rules = if rule.is_null() { json!([]) } else { json!([rule]) }; Setting { name: "A".into(), value, rules: serde_json::from_value(rules).unwrap(), ..Default::default() }.check(kind, &both) };
        assert!(check(Kind::Switch, json!(true), json!({ "platforms": ["web"], "from": "2.0", "percent": 5, "value": false })).is_ok());
        for (kind, value, rule) in [
            (Kind::Switch, json!("yes"), Value::Null), (Kind::Number, json!("5"), Value::Null), (Kind::Text, json!("a\0"), Value::Null), (Kind::Number, json!(5), json!({ "percent": 5, "value": "6" })),
            (Kind::Switch, json!(true), json!({ "percent": 101, "value": true })), (Kind::Switch, json!(true), json!({ "platforms": ["desktop"], "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "from": "2.0", "percent": 1, "value": true })), (Kind::Switch, json!(true), json!({ "platforms": ["web"], "from": "two", "percent": 1, "value": true })),
            (Kind::Switch, json!(true), json!({ "countries": ["de"], "percent": 1, "value": true }))] { assert!(check(kind, value.clone(), rule.clone()).is_err(), "{value} {rule}"); }
    }
}
