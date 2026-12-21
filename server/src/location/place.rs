//! Turns an address into a place. The address goes in, and only the place comes out.
use maxminddb::{MaxMindDbError, Reader};
use serde::Deserialize;
use std::{collections::BTreeMap, net::IpAddr, path::Path};

/// How exact an app wants to be. Set for each app in the admin app.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Detail { Off, Country, Region, City }

/// Empty means not known. Dwell never fills a gap with a guess.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Place { pub country: Option<String>, pub region: Option<String>, pub city: Option<String> }

#[derive(Deserialize)]
struct Record {
    country: Option<Country>,
    #[serde(default)]
    subdivisions: Vec<Named>,
    city: Option<Named>,
}
#[derive(Deserialize)]
struct Country { iso_code: Option<String> }
#[derive(Deserialize)]
struct Named { #[serde(default)] names: BTreeMap<String, String> }

pub struct Places(Reader<Vec<u8>>);

impl Places {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, MaxMindDbError> { Reader::open_readfile(path).map(Self) }

    pub fn find(&self, ip: IpAddr, detail: Detail) -> Result<Place, MaxMindDbError> {
        let none = Place::default();
        if detail == Detail::Off { return Ok(none) }
        let Some(r) = self.0.lookup(ip)?.decode::<Record>()? else { return Ok(none) };
        let name = |n: Option<&Named>| n?.names.get("en").filter(|s| !s.is_empty()).cloned();
        // DB-IP writes ZZ for "unknown".
        let country = r.country.and_then(|c| c.iso_code).filter(|c| c != "ZZ");
        if country.is_none() { return Ok(none) }
        Ok(Place {
            country,
            region: if detail >= Detail::Region { name(r.subdivisions.first()) } else { None },
            city: if detail >= Detail::City { name(r.city.as_ref()) } else { None },
        })
    }
}

/// Puts places with few people together, so that a report does not point at one person.
/// Returns the places that can be shown and the number of people in all others.
pub fn hide_small(people: &BTreeMap<String, u64>, least: u64) -> (BTreeMap<String, u64>, u64) {
    let (shown, hidden): (BTreeMap<_, _>, BTreeMap<_, _>) = people.clone().into_iter().partition(|(_, n)| *n >= least);
    let mut shown = shown;
    let mut other: u64 = hidden.values().sum();
    // One small place alone could be worked out from the total. The next smallest goes with it.
    if other > 0 && other < least && let Some(k) = shown.iter().min_by_key(|(_, n)| **n).map(|(k, _)| k.clone()) { other += shown.remove(&k).unwrap() }
    (shown, other)
}
