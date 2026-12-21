use dwell_server::location::address::{is_public, visitor};

fn find(peer: &str, forwarded: &str) -> Option<String> {
    let ours = ["10.0.0.0/8".parse().unwrap(), "2001:470:1::/48".parse().unwrap()];
    visitor(peer.parse().unwrap(), forwarded, &ours).map(|a| a.to_string())
}
fn some(s: &str) -> Option<String> { Some(s.into()) }

#[test]
fn direct_visitor_cannot_choose_an_address() {
    assert_eq!(find("81.2.69.160", ""), some("81.2.69.160"));
    assert_eq!(find("81.2.69.160", "8.8.8.8"), some("81.2.69.160"));
}

#[test]
fn behind_our_proxy() {
    assert_eq!(find("10.0.0.5", "81.2.69.160"), some("81.2.69.160"));
    assert_eq!(find("10.0.0.5", "81.2.69.160, 10.0.0.9"), some("81.2.69.160"));
    // The visitor sent "8.8.8.8" and our proxy added the true address after it.
    assert_eq!(find("10.0.0.5", "8.8.8.8, 81.2.69.160"), some("81.2.69.160"));
    assert_eq!(find("2001:470:1::5", "2a02:cf40::1"), some("2a02:cf40::1"));
}

#[test]
fn other_ways_to_write_an_address() {
    for written in ["81.2.69.160:51234", "::ffff:81.2.69.160", " 81.2.69.160 "] { assert_eq!(find("10.0.0.5", written), some("81.2.69.160"), "{written}"); }
    for written in ["[2a02:cf40::1]", "[2a02:cf40::1]:443"] { assert_eq!(find("10.0.0.5", written), some("2a02:cf40::1"), "{written}"); }
    assert_eq!(find("::ffff:10.0.0.5", "81.2.69.160"), some("81.2.69.160"));
}

#[test]
fn unknown_stays_unknown() {
    for forwarded in ["", "unknown", "81.2.69.160, garbage", "10.0.0.9", "192.168.1.4", "100.64.3.2", "999.1.1.1"] { assert_eq!(find("10.0.0.5", forwarded), None, "{forwarded}"); }
    assert_eq!(find("192.168.1.4", ""), None);
}

#[test]
fn public_addresses() {
    for a in ["1.1.1.1", "100.63.0.1", "100.128.0.1", "172.15.0.1", "172.32.0.1", "198.17.0.1", "2a00::1"] { assert!(is_public(&a.parse().unwrap()), "{a}"); }
    for a in ["0.0.0.0", "10.1.1.1", "127.0.0.1", "100.64.0.1", "100.127.255.255", "169.254.1.1", "172.16.0.1", "172.31.0.1", "192.0.2.1", "198.18.0.1", "198.19.0.1", "203.0.113.1", "224.0.0.1", "255.255.255.255", "::1", "fe80::1", "fc00::1", "2001:db8::1", "3fff::1"] { assert!(!is_public(&a.parse().unwrap()), "{a}"); }
}
