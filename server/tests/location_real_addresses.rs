//! Checks the real database with public addresses of universities and network offices, whose place is well known.
//! Countries must be right. Cities are counted and shown, because no database gets all of them right.
use dwell_server::location::place::{Detail, Places};

const KNOWN: &[(&str, &str, &str, &str)] = &[
    ("128.32.1.1", "US", "Berkeley", "University of California, Berkeley"), ("18.9.22.69", "US", "Cambridge", "MIT"),
    ("142.150.1.1", "CA", "Toronto", "University of Toronto"), ("200.160.2.3", "BR", "São Paulo", "NIC.br"),
    ("131.111.8.46", "GB", "Cambridge", "University of Cambridge"), ("129.67.1.1", "GB", "Oxford", "University of Oxford"),
    ("129.132.19.216", "CH", "Zurich", "ETH Zurich"), ("193.0.6.139", "NL", "Amsterdam", "RIPE NCC"),
    ("130.75.1.1", "DE", "Hanover", "Leibniz University Hannover"), ("129.187.1.1", "DE", "Munich", "Leibniz Supercomputing Centre"),
    ("130.225.1.1", "DK", "", "Danish research network"), ("130.237.1.1", "SE", "Stockholm", "Stockholm University"),
    ("129.240.1.1", "NO", "Oslo", "University of Oslo"), ("128.214.1.1", "FI", "Helsinki", "University of Helsinki"),
    ("133.11.0.1", "JP", "Tokyo", "University of Tokyo"), ("147.46.10.20", "KR", "Seoul", "Seoul National University"),
    ("140.112.8.116", "TW", "Taipei", "National Taiwan University"), ("166.111.4.100", "CN", "Beijing", "Tsinghua University"),
    ("103.21.124.1", "IN", "Mumbai", "IIT Bombay"), ("139.80.1.1", "NZ", "Dunedin", "University of Otago"),
    ("130.102.1.1", "AU", "Brisbane", "University of Queensland"), ("146.141.1.1", "ZA", "Johannesburg", "University of the Witwatersrand"),
];

#[test]
fn countries_are_right() {
    let places = Places::open("data/city.mmdb").expect("run scripts/fetch.sh first");
    let (mut wrong, mut cities, mut asked) = (Vec::new(), 0, 0);
    for (ip, country, city, who) in KNOWN {
        let p = places.find(ip.parse().unwrap(), Detail::City).unwrap();
        if p.country.as_deref() != Some(country) { wrong.push(format!("{who} {ip}: expected {country}, got {p:?}")); }
        if !city.is_empty() {
            asked += 1;
            // DB-IP adds the district: "Munich (Garching)".
            if p.city.as_deref().is_some_and(|c| c.starts_with(city)) { cities += 1 } else { println!("other city: {who}: {city}, got {:?} / {:?}", p.region, p.city) }
        }
    }
    println!("countries right: {} of {}, cities right: {cities} of {asked}", KNOWN.len() - wrong.len(), KNOWN.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
