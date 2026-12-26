//! Random tokens, and encryption of the credentials that Dwell stores.
use anyhow::Context;
use base64::{Engine, engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::{Aead, Payload}};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// 256 random bits that can stand in an address.
pub fn token() -> String { URL_SAFE_NO_PAD.encode(random::<32>()) }

/// Enough for random tokens. Passwords use Argon2.
pub fn hash(token: &str) -> Vec<u8> { Sha256::digest(token.as_bytes()).to_vec() }

pub fn base64_url(bytes: &[u8]) -> String { URL_SAFE_NO_PAD.encode(bytes) }

pub fn from_base64_url(text: &str) -> Option<Vec<u8>> { URL_SAFE_NO_PAD.decode(text).ok() }

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system gives random numbers");
    bytes
}

/// The key is given at start and never stored with the data.
pub struct Key { cipher: XChaCha20Poly1305, bytes: Vec<u8> }

impl Key {
    pub fn from_env() -> anyhow::Result<Self> { Self::new(&std::env::var("DWELL_SECRET_KEY").context("DWELL_SECRET_KEY is not set")?) }

    pub fn new(text: &str) -> anyhow::Result<Self> {
        let bytes = STANDARD.decode(text.trim()).ok().filter(|b| b.len() == 32).context("DWELL_SECRET_KEY must be 32 bytes in base64: openssl rand -base64 32")?;
        Ok(Self { cipher: XChaCha20Poly1305::new_from_slice(&bytes)?, bytes })
    }

    /// Recognises an ID that is easy to guess, like a number. Without the key nobody can try them all.
    pub fn digest(&self, text: &str) -> Vec<u8> {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.bytes).expect("any length is a key");
        mac.update(text.as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    /// Whether this is the digest of the text, without telling by the time how much of it fits.
    pub fn verify(&self, text: &str, digest: &[u8]) -> bool {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.bytes).expect("any length is a key");
        mac.update(text.as_bytes());
        mac.verify_slice(digest).is_ok()
    }

    /// `belongs_to` must be the same when opening, so a secret cannot be moved to another record.
    pub fn seal(&self, secret: &str, belongs_to: &str) -> Vec<u8> {
        let nonce = random::<24>();
        let sealed = self.cipher.encrypt(&XNonce::from(nonce), Payload { msg: secret.as_bytes(), aad: belongs_to.as_bytes() }).expect("a short text can always be encrypted");
        [&nonce[..], &sealed].concat()
    }

    pub fn open(&self, sealed: &[u8], belongs_to: &str) -> anyhow::Result<String> {
        let (nonce, sealed) = sealed.split_first_chunk::<24>().context("stored secret is too short")?;
        let secret = self.cipher.decrypt(&XNonce::from(*nonce), Payload { msg: sealed, aad: belongs_to.as_bytes() }).ok().context("a stored secret does not fit DWELL_SECRET_KEY")?;
        Ok(String::from_utf8(secret)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_opens_only_with_its_key_and_its_record() {
        let (key, other) = (Key::new(&STANDARD.encode([1; 32])).unwrap(), Key::new(&STANDARD.encode([2; 32])).unwrap());
        let mut sealed = key.seal("s3cret", "google");
        assert!(!sealed.windows(6).any(|w| w == b"s3cret"));
        assert_ne!(sealed, key.seal("s3cret", "google"));
        assert_eq!(key.open(&sealed, "google").unwrap(), "s3cret");
        assert!(key.open(&sealed, "github").is_err() && other.open(&sealed, "google").is_err() && key.open(b"short", "google").is_err());
        *sealed.last_mut().unwrap() ^= 1;
        assert!(key.open(&sealed, "google").is_err());
        assert!(Key::new("").is_err() && Key::new("c2hvcnQ=").is_err());
    }
}
