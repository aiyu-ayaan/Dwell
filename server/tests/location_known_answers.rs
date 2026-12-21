//! MaxMind's test file has invented places with answers that never change.
use dwell_server::location::place::{Detail, Place, Places, hide_small};
use std::collections::BTreeMap;

fn find(ip: &str, detail: Detail) -> Place {
    Places::open("data/city-test.mmdb").expect("run scripts/fetch.sh first").find(ip.parse().unwrap(), detail).unwrap()
}
fn place(country: &str, region: &str, city: &str) -> Place {
    let word = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty());
    Place { country: word(country), region: word(region), city: word(city) }
}

#[test]
fn country_region_and_city() {
    assert_eq!(find("81.2.69.160", Detail::City), place("GB", "England", "London"));
    assert_eq!(find("89.160.20.112", Detail::City), place("SE", "Östergötland County", "Linköping"));
}

#[test]
fn an_app_gets_only_what_it_asked_for() {
    assert_eq!(find("81.2.69.160", Detail::Region), place("GB", "England", ""));
    assert_eq!(find("81.2.69.160", Detail::Country), place("GB", "", ""));
    assert_eq!(find("81.2.69.160", Detail::Off), Place::default());
}

#[test]
fn a_gap_stays_a_gap() {
    assert_eq!(find("2001:218::1", Detail::City), place("JP", "", "")); // country known, city not
    assert_eq!(find("10.0.0.1", Detail::City), Place::default());
}

#[test]
fn small_places_are_hidden_and_nobody_is_lost() {
    let count = |list: &[(&str, u64)]| list.iter().map(|(k, n)| (k.to_string(), *n)).collect::<BTreeMap<_, _>>();
    let people = count(&[("Berlin", 120), ("Hamburg", 40), ("Ulm", 3), ("Emden", 9)]);
    assert_eq!(hide_small(&people, 10), (count(&[("Berlin", 120), ("Hamburg", 40)]), 12));
    // Three people alone in "other" would still point at Ulm.
    let people = count(&[("Berlin", 120), ("Hamburg", 40), ("Ulm", 3)]);
    assert_eq!(hide_small(&people, 10), (count(&[("Berlin", 120)]), 43));
    let people = count(&[("Berlin", 120)]);
    assert_eq!(hide_small(&people, 10), (people, 0));
}
