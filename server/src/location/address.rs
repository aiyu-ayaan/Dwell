//! Finds the visitor's own address, also when the request came through proxies.
use ipnet::IpNet;
use std::net::{IpAddr, SocketAddr};

/// `peer` is who opened the connection. `forwarded` is the X-Forwarded-For header, which anyone can fake.
/// It is read from right to left, only as far as our own proxies wrote it.
/// Nothing is returned when the visitor's address cannot be known.
pub fn visitor(peer: IpAddr, forwarded: &str, our_proxies: &[IpNet]) -> Option<IpAddr> {
    let ours = |ip: &IpAddr| our_proxies.iter().any(|n| n.contains(ip));
    let peer = peer.to_canonical();
    if !ours(&peer) { return Some(peer).filter(is_public) }
    for part in forwarded.rsplit(',') {
        let ip = parse(part.trim())?; // a broken entry: do not guess what stood there
        if !ours(&ip) { return Some(ip).filter(is_public) }
    }
    None
}

/// Accepts `1.2.3.4`, `1.2.3.4:5678`, `2001:db8::1`, `[2001:db8::1]` and `[2001:db8::1]:5678`.
fn parse(s: &str) -> Option<IpAddr> {
    let ip = s.parse::<IpAddr>().ok()
        .or_else(|| s.parse::<SocketAddr>().ok().map(|a| a.ip()))
        .or_else(|| s.strip_prefix('[')?.strip_suffix(']')?.parse().ok())?;
    Some(ip.to_canonical()) // ::ffff:1.2.3.4 becomes 1.2.3.4
}

/// Only public addresses have a place. Home, office and carrier networks do not.
pub fn is_public(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [x, y, z, _] = a.octets();
            !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_documentation() || a.is_multicast()
                || x == 0 || x >= 240 || (x == 100 && y & 0xc0 == 64) || (x == 198 && y & 0xfe == 18) || (x, y, z) == (192, 0, 0))
        }
        IpAddr::V6(a) => { let s = a.segments(); s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && s[1] == 0xdb8) && !(s[0] == 0x3fff && s[1] < 0x1000) }
    }
}
