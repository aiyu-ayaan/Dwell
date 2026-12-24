//! Codes of an authenticator app: TOTP, RFC 6238. SHA-1, 6 digits and 30 seconds, because many apps ignore any other choice.
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;

const LETTERS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Which 30 seconds a time is in.
pub fn step(seconds: i64) -> i64 { seconds / 30 }

fn number(secret: &[u8], step: i64) -> u32 {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("a key of any length");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = usize::from(hash[19] & 15);
    u32::from_be_bytes([hash[at], hash[at + 1], hash[at + 2], hash[at + 3]]) & 0x7fff_ffff
}

pub fn code(secret: &[u8], step: i64) -> String { format!("{:06}", number(secret, step) % 1_000_000) }

/// The step a code belongs to, one early or late for clocks that differ. A step up to `used` does not count again.
pub fn find(secret: &[u8], given: &str, now: i64, used: i64) -> Option<i64> {
    (step(now) - 1..=step(now) + 1).find(|s| *s > used && code(secret, *s) == given)
}

/// Base32 without padding, in small letters.
pub fn base32(bytes: &[u8]) -> String {
    let bit = |i: usize| bytes.get(i / 8).map_or(0, |b| b >> (7 - i % 8) & 1);
    (0..bytes.len() * 8).step_by(5).map(|i| LETTERS[usize::from((0..5).fold(0, |n, j| n << 1 | bit(i + j)))] as char).collect()
}

pub fn from_base32(text: &str) -> Option<Vec<u8>> {
    let values: Vec<u8> = text.bytes().map(|c| LETTERS.iter().position(|l| *l == c.to_ascii_lowercase()).map(|p| p as u8)).collect::<Option<_>>()?;
    let bit = |i: usize| values[i / 5] >> (4 - i % 5) & 1;
    Some((0..values.len() * 5 / 8).map(|i| (0..8).fold(0, |n, j| n << 1 | bit(i * 8 + j))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"12345678901234567890";

    #[test]
    fn the_examples_of_rfc_6238() {
        for (time, expected) in [(59, "94287082"), (1_111_111_109, "07081804"), (1_111_111_111, "14050471"), (1_234_567_890, "89005924"), (2_000_000_000, "69279037"), (20_000_000_000, "65353130")] {
            assert_eq!(format!("{:08}", number(SECRET, step(time)) % 100_000_000), expected, "{time}");
            assert_eq!(code(SECRET, step(time)), expected[2..], "{time}");
        }
    }

    #[test]
    fn one_step_early_or_late_and_never_twice() {
        let now = 1_111_111_111;
        for (off, fits) in [(-2, false), (-1, true), (0, true), (1, true), (2, false)] {
            let there = step(now) + off;
            assert_eq!(find(SECRET, &code(SECRET, there), now, 0), fits.then_some(there), "{off}");
        }
        let given = code(SECRET, step(now));
        assert_eq!(find(SECRET, &given, now, step(now)), None);
        assert_eq!(find(SECRET, &given, now, step(now) - 1), Some(step(now)));
        assert_eq!(find(SECRET, "", now, 0), None);
    }

    #[test]
    fn base32_as_in_rfc_4648() {
        for (plain, text) in [("", ""), ("f", "my"), ("fo", "mzxq"), ("foo", "mzxw6"), ("foob", "mzxw6yq"), ("fooba", "mzxw6ytb"), ("foobar", "mzxw6ytboi")] {
            assert_eq!(base32(plain.as_bytes()), text);
            assert_eq!(from_base32(&text.to_uppercase()).unwrap(), plain.as_bytes());
        }
        assert!(from_base32("a1").is_none());
    }
}
