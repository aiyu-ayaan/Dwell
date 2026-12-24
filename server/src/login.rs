//! ID tokens of the login service that an app uses anyway, for example Firebase, Auth0 or Keycloak (OpenID Connect).
//! Only the saved keys of that service count. A token never says where its key is, and never chooses another kind of check.
use aws_lc_rs::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How far the clock of the login service may be ahead of ours, in seconds.
const CLOCK: f64 = 60.0;

/// Why a token names nobody. The text is for the test in the settings; apps get a word, see identify.rs.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    #[error("This is not a token. A token has three parts with dots between them")]
    Form,
    #[error("The token is signed in a way that Dwell does not accept. It has to be RS256 or ES256")]
    Algorithm,
    #[error("The token is not signed by this login service")]
    Signature,
    #[error("The token comes from another login service")]
    Issuer,
    #[error("The token was made for another client ID")]
    Audience,
    #[error("The token is not valid yet")]
    Early,
    #[error("The token does not say who signed in")]
    Nobody,
    #[error("The token has expired. Sign in again and take a new one")]
    Expired,
    /// The only one that may change by itself: the service may have a new key that is not read yet.
    #[error("The token is signed with a key that is not known yet")]
    NewKey,
}

/// A public key as the service publishes it (RFC 7517). Unknown fields are left out.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PublicKey {
    kty: String,
    #[serde(skip_serializing_if = "Option::is_none")] kid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] alg: Option<String>,
    #[serde(rename = "use", skip_serializing_if = "Option::is_none")] usage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] crv: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] n: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] e: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] x: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] y: Option<String>,
}

/// The keys from the answer of a service that can check a signature. Others are left out, so one strange key does no harm.
pub fn usable(answer: &Value) -> Vec<PublicKey> {
    let all = answer["keys"].as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter().filter_map(|k| PublicKey::deserialize(k).ok()).filter(|k| k.algorithm().is_some()).take(50).collect()
}

fn decode(text: &str) -> Option<Vec<u8>> { URL_SAFE_NO_PAD.decode(text).ok() }

/// Numbers in a key have a fixed length, or none in front that is zero.
fn number(text: &Option<String>) -> Option<Vec<u8>> {
    let bytes = decode(text.as_deref()?.trim_end_matches('='))?;
    Some(bytes.into_iter().skip_while(|b| *b == 0).collect())
}

impl PublicKey {
    /// The key decides how it is used, not the token.
    fn algorithm(&self) -> Option<&'static str> {
        if self.usage.as_deref().is_some_and(|u| u != "sig") { return None }
        let found = match self.kty.as_str() {
            "RSA" if number(&self.n)?.len() >= 256 && !number(&self.e)?.is_empty() => "RS256",
            "EC" if self.crv.as_deref() == Some("P-256") && self.point().is_some() => "ES256",
            _ => return None,
        };
        self.alg.as_deref().is_none_or(|a| a == found).then_some(found)
    }

    fn point(&self) -> Option<Vec<u8>> {
        let (x, y) = (decode(self.x.as_deref()?)?, decode(self.y.as_deref()?)?);
        (x.len() == 32 && y.len() == 32).then(|| [&[4][..], &x, &y].concat())
    }

    fn signed(&self, text: &[u8], signature: &[u8]) -> Option<()> {
        match self.algorithm()? {
            "RS256" => RsaPublicKeyComponents { n: number(&self.n)?, e: number(&self.e)? }.verify(&signature::RSA_PKCS1_2048_8192_SHA256, text, signature).ok(),
            _ => UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, self.point()?).verify(text, signature).ok(),
        }
    }
}

#[derive(Deserialize)]
struct Head { alg: String, kid: Option<String>, crit: Option<Value> }

fn head(token: &str) -> Option<Head> { serde_json::from_slice(&decode(token.split('.').next()?)?).ok() }

/// Decides only which check runs. Each check has its own keys, so a token cannot use a public key as a secret one.
pub fn algorithm(token: &str) -> Option<String> { Some(head(token)?.alg) }

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience { One(String), Many(Vec<String>) }

#[derive(Deserialize)]
pub struct Claims { iss: Option<String>, sub: Option<String>, aud: Option<Audience>, azp: Option<String>, exp: Option<f64>, nbf: Option<f64>, iat: Option<f64> }

impl Claims {
    pub fn read(part: &str) -> Result<Self, Refused> { decode(part).and_then(|c| serde_json::from_slice(&c).ok()).ok_or(Refused::Form) }

    /// The company's ID of the person, unless it is too early or too late. `must_end`: a token without an end is refused.
    pub fn person(&self, now: i64, must_end: bool) -> Result<String, Refused> {
        let now = now as f64;
        if self.nbf.is_some_and(|t| t > now + CLOCK) { return Err(Refused::Early) }
        let sub = self.sub.as_ref().filter(|s| good_user(s)).ok_or(Refused::Nobody)?;
        // Last, so that "expired" always means: a fresh one of the same kind will do.
        match self.exp { Some(t) if t <= now => Err(Refused::Expired), None if must_end => Err(Refused::Form), _ => Ok(sub.clone()) }
    }
}

pub fn good_user(id: &str) -> bool { !id.trim().is_empty() && id.chars().count() <= 200 && !id.contains('\0') }

/// The login service of one app, as the settings have it.
#[derive(Debug)]
pub struct Service {
    pub issuer: String,
    pub audiences: Vec<String>,
    pub keys: Vec<PublicKey>,
    /// When the keys were asked for, in seconds.
    pub keys_at: i64,
}

impl Service {
    /// The service's ID of the person who signed in.
    pub fn user(&self, token: &str, now: i64) -> Result<String, Refused> {
        let parts: Vec<_> = token.split('.').collect();
        let [_, body, signature] = parts[..] else { return Err(Refused::Form) };
        let Head { alg, kid, crit } = head(token).ok_or(Refused::Form)?;
        // "crit" asks for a rule that is not known here, and then the token has to be refused (RFC 7515, 4.1.11).
        if !["RS256", "ES256"].contains(&alg.as_str()) || crit.is_some() { return Err(Refused::Algorithm) }
        let signature = decode(signature).ok_or(Refused::Form)?;
        let claims = Claims::read(body)?;
        let person = self.for_us(&claims).and_then(|()| claims.person(now, true));

        // Nothing in the token is believed before one of these keys fits.
        let signed = token.rsplit_once('.').ok_or(Refused::Form)?.0.as_bytes();
        let mut fitting = self.keys.iter().filter(|k| k.algorithm() == Some(&alg) && (kid.is_none() || k.kid == kid)).peekable();
        let known = kid.is_some() && fitting.peek().is_some();
        if fitting.any(|k| k.signed(signed, &signature).is_some()) { return person }
        if known { return Err(Refused::Signature) }
        person?;
        // A new key? Not if the keys were read after this token was made: then its key would be among them.
        let made = claims.iat.ok_or(Refused::Signature)?;
        if made > now as f64 + CLOCK || made + CLOCK <= self.keys_at as f64 { Err(Refused::Signature) } else { Err(Refused::NewKey) }
    }

    fn for_us(&self, claims: &Claims) -> Result<(), Refused> {
        if claims.iss.as_ref() != Some(&self.issuer) { return Err(Refused::Issuer) }
        let ours = |id: &String| self.audiences.contains(id);
        let good = match &claims.aud {
            Some(Audience::One(id)) => ours(id),
            // With several, "azp" names the one that asked for the token.
            Some(Audience::Many(ids)) => ids.iter().any(ours) && (ids.len() == 1 || claims.azp.as_ref().is_none_or(ours)),
            None => false,
        };
        if good { Ok(()) } else { Err(Refused::Audience) }
    }
}
