//! Android Key Attestation: the phone's hardware signs which app asked, so this cannot be made up like a header.
//! https://developer.android.com/privacy-and-security/security-key-attestation
use crate::secret::{self, Key};
use std::collections::HashSet;
use x509_parser::{certificate::X509Certificate, pem::parse_x509_pem, prelude::FromDer};

/// Google's roots from https://android.googleapis.com/attestation/root. A chain must end with one of their keys.
const ROOTS: &str = include_str!("attest/roots.json");
const ATTESTATION: &str = "1.3.6.1.4.1.11129.2.1.17";
/// Only certificates that Google hands out to a phone over the net have it. They are short-lived.
const PROVISIONED: &str = "1.3.6.1.4.1.11129.2.1.30";
const MOST_CERTIFICATES: usize = 10;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Refused { Chain, Root, Revoked, Expired, Extension, Challenge, Software, Unlocked, NoApp }

/// The apps that share the key's owner, and the SHA-256 of the certificates that signed them.
#[derive(Debug)]
pub struct Attested { pub packages: Vec<String>, pub signers: Vec<String> }

/// What the phone signs. Valid for some minutes, and only for this app. Nothing is kept for it.
pub fn challenge(key: &Key, app: i32, now: i64) -> String { signed(key, &format!("challenge|{app}"), &(now + 600).to_string()) }

pub fn challenge_is_ours(key: &Key, app: i32, text: &str, now: i64) -> bool { read_signed(key, &format!("challenge|{app}"), text).and_then(|t| t.parse::<i64>().ok()).is_some_and(|end| end >= now) }

/// What a build that proved itself sends with each request.
/// shortcut: whoever owns a real phone with the real app can copy it for these hours. Binding it to the phone's key would need a signature on every request.
pub fn pass(key: &Key, app: i32, package: &str, signer: &str, now: i64) -> String { signed(key, &format!("pass|{app}"), &format!("{}|{package}|{signer}", now + PASS_SECONDS)) }

pub const PASS_SECONDS: i64 = 6 * 3600;

/// The package and signer of a pass that is ours and has not run out.
pub fn read_pass(key: &Key, app: i32, text: &str, now: i64) -> Option<(String, String)> {
    let mut parts = read_signed(key, &format!("pass|{app}"), text)?.split('|');
    let (end, package, signer) = (parts.next()?.parse::<i64>().ok()?, parts.next()?, parts.next()?);
    (end >= now).then(|| (package.into(), signer.into()))
}

fn signed(key: &Key, kind: &str, text: &str) -> String { format!("{text}|{}", secret::base64_url(&key.digest(&format!("{kind}|{text}")))) }

fn read_signed<'a>(key: &Key, kind: &str, signed: &'a str) -> Option<&'a str> {
    let (text, mac) = signed.rsplit_once('|')?;
    key.verify(&format!("{kind}|{text}"), &secret::from_base64_url(mac)?).then_some(text)
}

/// The public keys of the roots.
pub fn roots() -> Vec<Vec<u8>> {
    let pems: Vec<String> = serde_json::from_str(ROOTS).expect("roots.json is a list");
    pems.iter().map(|pem| {
        let (_, pem) = parse_x509_pem(pem.as_bytes()).expect("a root is a PEM");
        pem.parse_x509().expect("a root is a certificate").public_key().raw.to_vec()
    }).collect()
}

/// `chain` is DER, the phone's new key first. `revoked` holds serial numbers as Google lists them.
pub fn verify(chain: &[Vec<u8>], challenge: &[u8], roots: &[Vec<u8>], revoked: &HashSet<String>, now: i64) -> Result<Attested, Refused> {
    if !(2..=MOST_CERTIFICATES).contains(&chain.len()) { return Err(Refused::Chain) }
    let certificates = chain.iter().map(|der| match X509Certificate::from_der(der) { Ok(([], c)) => Ok(c), _ => Err(Refused::Chain) }).collect::<Result<Vec<_>, _>>()?;
    for pair in certificates.windows(2) { pair[0].verify_signature(Some(pair[1].public_key())).map_err(|_| Refused::Chain)?; }
    let root = certificates.last().expect("two or more");
    // By key, not by certificate: old phones carry an old certificate of the same root, and it has run out.
    if !roots.iter().any(|key| key == root.public_key().raw) { return Err(Refused::Root) }
    root.verify_signature(None).map_err(|_| Refused::Root)?;
    if certificates.iter().any(|c| revoked.contains(&serial(c))) { return Err(Refused::Revoked) }
    // Keys from the factory stay valid after their date, the handed out ones do not.
    let provisioned = certificates.iter().any(|c| extension(c, PROVISIONED).is_some());
    if provisioned && certificates[1..].iter().any(|c| c.validity().not_after.timestamp() < now) { return Err(Refused::Expired) }
    // The key of the leaf may only be described by the leaf. A second description anywhere means that somebody signed on with an attested key.
    if certificates[1..].iter().any(|c| extension(c, ATTESTATION).is_some()) { return Err(Refused::Extension) }
    let described = extension(&certificates[0], ATTESTATION).ok_or(Refused::Extension)?;
    read(described, challenge)
}

fn serial(c: &X509Certificate) -> String {
    let hex: String = c.raw_serial().iter().map(|b| format!("{b:02x}")).collect();
    hex.trim_start_matches('0').to_owned()
}

fn extension<'a>(c: &X509Certificate<'a>, oid: &str) -> Option<&'a [u8]> { c.extensions().iter().find(|e| e.oid.to_id_string() == oid).map(|e| e.value) }

/// Takes one DER value: its tag number and its content.
fn take<'a>(from: &mut &'a [u8]) -> Option<(u32, &'a [u8])> {
    let (&first, mut rest) = from.split_first()?;
    let mut tag = u32::from(first & 0x1f);
    if tag == 0x1f {
        tag = 0;
        loop {
            let (&b, after) = rest.split_first()?;
            rest = after;
            tag = tag.checked_mul(128)? + u32::from(b & 0x7f);
            if b & 0x80 == 0 { break }
        }
    }
    let (&length, mut rest) = rest.split_first()?;
    let mut size = usize::from(length);
    if length & 0x80 != 0 {
        let bytes = usize::from(length & 0x7f);
        if !(1..=4).contains(&bytes) { return None }
        let (digits, after) = rest.split_at_checked(bytes)?;
        size = digits.iter().fold(0, |n, &b| n * 256 + usize::from(b));
        rest = after;
    }
    let (content, after) = rest.split_at_checked(size)?;
    *from = after;
    Some((tag, content))
}

fn values(mut content: &[u8]) -> Option<Vec<(u32, &[u8])>> {
    let mut all = Vec::new();
    while !content.is_empty() { all.push(take(&mut content)?); }
    Some(all)
}

/// The content of the one value inside.
fn inside(mut content: &[u8]) -> Option<&[u8]> { take(&mut content).map(|(_, c)| c).filter(|_| content.is_empty()) }

fn read(extension: &[u8], challenge: &[u8]) -> Result<Attested, Refused> {
    let bad = || Refused::Extension;
    let fields = values(inside(extension).ok_or_else(bad)?).ok_or_else(bad)?;
    let [_, (_, level), _, (_, keeper), (_, asked), _, (_, software), (_, hardware)] = fields[..] else { return Err(bad()) };
    if asked != challenge { return Err(Refused::Challenge) }
    // 1 is the trusted environment, 2 a separate chip. 0 is software, which anyone can write.
    if ![level, keeper].iter().all(|l| matches!(l, [1 | 2])) { return Err(Refused::Software) }
    let software = values(software).ok_or_else(bad)?;
    let hardware = values(hardware).ok_or_else(bad)?;
    let field = |list: &[(u32, &[u8])], tag| list.iter().find(|(t, _)| *t == tag).and_then(|(_, c)| inside(c)).map(<[u8]>::to_vec);
    // Only a locked phone that started an untouched system fills in the app truthfully.
    let trust = field(&hardware, 704).ok_or(Refused::Unlocked)?;
    let trust = values(&trust).ok_or_else(bad)?;
    let [_, (_, locked), (_, state), ..] = trust[..] else { return Err(bad()) };
    if locked == [0] || state != [0] { return Err(Refused::Unlocked) }
    let app = field(&software, 709).or_else(|| field(&hardware, 709)).ok_or(Refused::NoApp)?;
    let app = values(inside(&app).ok_or_else(bad)?).ok_or_else(bad)?;
    let [(_, packages), (_, signers)] = app[..] else { return Err(bad()) };
    let packages = values(packages).ok_or_else(bad)?.iter().map(|(_, p)| String::from_utf8(values(p)?.first()?.1.to_vec()).ok()).collect::<Option<Vec<_>>>().ok_or_else(bad)?;
    let signers = values(signers).ok_or_else(bad)?.iter().map(|(_, s)| s.iter().map(|b| format!("{b:02x}")).collect()).collect();
    Ok(Attested { packages, signers })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};

    fn chain(pem: &str) -> Vec<Vec<u8>> {
        pem.split("-----BEGIN CERTIFICATE-----").skip(1).map(|part| {
            let body: String = part.split("-----END").next().unwrap().chars().filter(|c| !c.is_whitespace()).collect();
            STANDARD.decode(body).unwrap()
        }).collect()
    }
    macro_rules! real { ($name:literal) => { chain(include_str!(concat!("../tests/data/attest/", $name, ".pem"))) } }
    fn check(chain: &[Vec<u8>], challenge: &str, now: i64) -> Result<Attested, Refused> { verify(chain, challenge.as_bytes(), &roots(), &HashSet::new(), now) }

    /// Chains of real phones from https://github.com/android/keyattestation (Apache-2.0), with the challenge each was made for.
    #[test]
    fn real_phones() {
        for (chain, challenge) in [(real!("caiman-sdk36-TEE_EC_RKP"), "d688d763-6118-4ca6-94b2-e6cd9ed7e4e4"), (real!("frankel-sdk37-TEE_EC_2026"), "146aaf16-7814-4e44-acdb-e5d652a7b602"), (real!("tegu-sdk36-TEE_EC_2026_ROOT"), "6417f92c-daef-4cc1-8828-5bb39338ffd5")] {
            let app = check(&chain, challenge, 0).unwrap();
            assert!(app.packages.iter().all(|p| p.contains('.')) && !app.packages.is_empty(), "{app:?}");
            assert!(app.signers.iter().all(|s| s.len() == 64) && !app.signers.is_empty(), "{app:?}");

            assert_eq!(check(&chain, "another", 0).unwrap_err(), Refused::Challenge);
            // Handed out certificates run out.
            assert_eq!(check(&chain, challenge, i64::MAX).unwrap_err(), Refused::Expired);
            let leaked = HashSet::from([serial(&X509Certificate::from_der(&chain[1]).unwrap().1)]);
            assert_eq!(verify(&chain, challenge.as_bytes(), &roots(), &leaked, 0).unwrap_err(), Refused::Revoked);
            assert_eq!(verify(&chain, challenge.as_bytes(), &[], &HashSet::new(), 0).unwrap_err(), Refused::Root);
            // Without a link the signatures do not fit.
            assert_eq!(check(&[chain[0].clone(), chain[2].clone()], challenge, 0).unwrap_err(), Refused::Chain);
            let mut changed = chain.clone();
            let end = changed[0].len() - 1;
            changed[0][end] ^= 1;
            assert_eq!(check(&changed, challenge, 0).unwrap_err(), Refused::Chain);
        }
    }

    #[test]
    fn a_challenge_and_a_pass_count_only_for_their_app_and_time() {
        let (key, other) = (Key::new(&STANDARD.encode([1; 32])).unwrap(), Key::new(&STANDARD.encode([2; 32])).unwrap());
        let asked = challenge(&key, 7, 100);
        assert!(asked.len() <= 128 && challenge_is_ours(&key, 7, &asked, 100));
        assert!(!challenge_is_ours(&key, 8, &asked, 100) && !challenge_is_ours(&other, 7, &asked, 100) && !challenge_is_ours(&key, 7, &asked, 701));
        let got = pass(&key, 7, "a.b", "cd", 100);
        assert_eq!(read_pass(&key, 7, &got, 100), Some(("a.b".into(), "cd".into())));
        assert!(read_pass(&key, 8, &got, 100).is_none() && read_pass(&key, 7, &got.replace("a.b", "a.c"), 100).is_none() && read_pass(&key, 7, &got, 101 + PASS_SECONDS).is_none());
        // One cannot be used as the other.
        assert!(read_pass(&key, 7, &asked, 100).is_none() && !challenge_is_ours(&key, 7, &got, 100));
    }

    #[test]
    fn phones_that_cannot_be_trusted() {
        for chain in [real!("blueline-sdk28-TEE_EC_NONE"), real!("blueline-sdk28-SB_RSA_NONE"), real!("tokay-sdk37-TEE_MLDSA_RKP")] { assert_eq!(check(&chain, "challenge", 0).unwrap_err(), Refused::Unlocked); }
        assert_eq!(check(&real!("walleye-sdk27-TEE_EC_NONE"), "912895e0-3e19-4327-a0fb-91e2f3f46cdb", 0).unwrap_err(), Refused::Unlocked);
        // An emulator signs with Android's software root, which everyone has.
        assert_eq!(check(&real!("marlin-sdk29-TEE_EC_NONE"), "challenge", 0).unwrap_err(), Refused::Root);
        assert_eq!(check(&[], "challenge", 0).unwrap_err(), Refused::Chain);
        assert_eq!(check(&[vec![1, 2, 3], vec![4]], "challenge", 0).unwrap_err(), Refused::Chain);
    }
}
