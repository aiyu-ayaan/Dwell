//! Shows what the database knows. usage: cargo run --example locate -- <address>...      or: locate speed
use dwell_server::location::{address::is_public, place::{Detail, Places}};
use std::{net::{IpAddr, Ipv4Addr}, time::Instant};

fn main() {
    let places = Places::open("data/city.mmdb").expect("run scripts/fetch.sh first");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["speed"] {
        let addresses: Vec<IpAddr> = (1..=1_000_000u32).map(|i| Ipv4Addr::from(i.wrapping_mul(2_654_435_761)).into()).filter(is_public).collect();
        let start = Instant::now();
        let known = addresses.iter().filter(|a| places.find(**a, Detail::City).unwrap().country.is_some()).count();
        let s = start.elapsed().as_secs_f64();
        println!("{} public addresses, {:.1}% with a country, {:.0} a second on one core", addresses.len(), known as f64 / addresses.len() as f64 * 100.0, addresses.len() as f64 / s);
        return;
    }
    for a in args { println!("{a:40} {:?}", places.find(a.parse().expect("an address"), Detail::City).unwrap()); }
}
